use font8x8::{UnicodeFonts, BASIC_FONTS};
use std::error::Error;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as WrapperConnectionExt;

const W: usize = 420;
const H: usize = 560;
const BG: u32 = 0x111827;
const PANEL: u32 = 0x1f2937;
const BUTTON: u32 = 0x374151;
const ACCENT: u32 = 0x2563eb;
const TEXT: u32 = 0xf9fafb;
const MUTED: u32 = 0x9ca3af;

#[derive(Clone, Copy, PartialEq)]
enum Mode { Standard, Scientific, Programmer }

struct Fb { pixels: Vec<u32> }

impl Fb {
    fn new() -> Self { Self { pixels: vec![BG; W * H] } }
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
        for yy in y..(y + h).min(H) {
            let start = yy * W + x.min(W);
            let end = yy * W + (x + w).min(W);
            if start < end { self.pixels[start..end].fill(color); }
        }
    }
    fn text(&mut self, x: usize, y: usize, value: &str, color: u32, scale: usize) {
        let mut ox = x;
        for ch in value.chars() {
            if let Some(glyph) = BASIC_FONTS.get(ch) {
                for (gy, row) in glyph.iter().enumerate() {
                    for gx in 0..8 {
                        if row & (1 << gx) != 0 {
                            self.rect(ox + gx * scale, y + gy * scale, scale, scale, color);
                        }
                    }
                }
            }
            ox += 8 * scale;
        }
    }
    fn button(&mut self, x: usize, y: usize, w: usize, h: usize, label: &str, color: u32) {
        self.rect(x, y, w, h, color);
        let tw = label.chars().count() * 8;
        self.text(x + w.saturating_sub(tw) / 2, y + h / 2 - 4, label, TEXT, 1);
    }
}

#[derive(Clone, Copy)]
struct Out {
    depth: u8, bpp: u8, pad: u8,
    rmask: u32, gmask: u32, bmask: u32,
    msb_first: bool,
}

impl Out {
    fn detect(conn: &impl Connection, screen_num: usize) -> Result<Self, Box<dyn Error>> {
        let setup = conn.setup();
        let screen = setup.roots.get(screen_num).ok_or("X11 screen not found")?;
        let depth = screen.root_depth;
        let format = setup.pixmap_formats.iter().find(|f| f.depth == depth)
            .ok_or("X11 pixmap format for root depth not found")?;
        let visual = screen.allowed_depths.iter().flat_map(|d| d.visuals.iter())
            .find(|v| v.visual_id == screen.root_visual).ok_or("X11 root visual not found")?;
        if !matches!(format.bits_per_pixel, 16 | 24 | 32) {
            return Err(format!("Unsupported X11 pixel format: {} bpp", format.bits_per_pixel).into());
        }
        Ok(Self {
            depth, bpp: format.bits_per_pixel, pad: format.scanline_pad,
            rmask: visual.red_mask, gmask: visual.green_mask, bmask: visual.blue_mask,
            msb_first: setup.image_byte_order == ImageOrder::MSB_FIRST,
        })
    }
    fn pack(channel: u32, mask: u32) -> u32 {
        if mask == 0 { return 0; }
        let shift = mask.trailing_zeros();
        let bits = (mask >> shift).count_ones();
        let max = (1u32 << bits) - 1;
        (((channel * max + 127) / 255) << shift) & mask
    }
    fn row_bytes(&self, width: usize) -> usize {
        let bits = width * self.bpp as usize;
        let pad = (self.pad as usize).max(8);
        (bits + pad - 1) / pad * (pad / 8)
    }
    fn convert_row(&self, src: &[u32], out: &mut Vec<u8>) {
        let start = out.len();
        for &p in src {
            let v = Self::pack((p >> 16) & 255, self.rmask)
                | Self::pack((p >> 8) & 255, self.gmask)
                | Self::pack(p & 255, self.bmask);
            match self.bpp {
                32 => {
                    let bytes = if self.msb_first { v.to_be_bytes() } else { v.to_le_bytes() };
                    out.extend_from_slice(&bytes);
                }
                24 => {
                    let b = if self.msb_first { v.to_be_bytes() } else { v.to_le_bytes() };
                    if self.msb_first { out.extend_from_slice(&b[1..4]); }
                    else { out.extend_from_slice(&b[..3]); }
                }
                16 => {
                    let h = v as u16;
                    let bytes = if self.msb_first { h.to_be_bytes() } else { h.to_le_bytes() };
                    out.extend_from_slice(&bytes);
                }
                _ => unreachable!(),
            }
        }
        out.resize(start + self.row_bytes(src.len()), 0);
    }
}

/// Top-left corner of the fixed W x H surface, centered inside the window.
fn surface_offset(window_size: (u16, u16)) -> (i32, i32) {
    (
        (i32::from(window_size.0) - W as i32) / 2,
        (i32::from(window_size.1) - H as i32) / 2,
    )
}

/// Convert a window position to a surface position, or None when it is outside the surface.
fn to_surface(window_size: (u16, u16), x: i16, y: i16) -> Option<(usize, usize)> {
    let (offset_x, offset_y) = surface_offset(window_size);
    let sx = usize::try_from(i32::from(x) - offset_x).ok()?;
    let sy = usize::try_from(i32::from(y) - offset_y).ok()?;
    (sx < W && sy < H).then_some((sx, sy))
}

fn present<C: Connection>(
    conn: &C, window: Window, gc: Gcontext, fb: &Fb, out: Out, max_request: usize,
    window_size: (u16, u16),
) -> Result<(), Box<dyn Error>> {
    let (window_width, window_height) = window_size;
    let (offset_x, offset_y) = surface_offset(window_size);
    conn.clear_area(false, window, 0, 0, window_width, window_height)?;
    let row_bytes = out.row_bytes(W);
    let rows_per_request = ((max_request.saturating_sub(64)) / row_bytes).clamp(1, H);
    let mut y = 0usize;
    let mut data = Vec::with_capacity(rows_per_request * row_bytes);
    while y < H {
        let count = rows_per_request.min(H - y);
        data.clear();
        for row in y..y + count {
            out.convert_row(&fb.pixels[row * W..(row + 1) * W], &mut data);
        }
        conn.put_image(ImageFormat::Z_PIXMAP, window, gc, W as u16, count as u16,
            offset_x as i16, (offset_y + y as i32) as i16, 0, out.depth, &data)?;
        y += count;
    }
    conn.flush()?;
    Ok(())
}

fn calculate(expr: &str) -> String {
    match meval::eval_str(expr) {
        Ok(v) if v.is_finite() => format!("{:.10}", v).trim_end_matches('0').trim_end_matches('.').to_string(),
        Ok(_) => "Error: non-finite".into(),
        Err(_) => "Invalid expression".into(),
    }
}

fn draw(fb: &mut Fb, mode: Mode, expression: &str, result: &str, history: &[String]) {
    fb.pixels.fill(BG);
    fb.text(18, 20, "RPI CALCULATOR", TEXT, 2);
    fb.button(10, 55, 130, 28, "STANDARD", if mode == Mode::Standard { ACCENT } else { BUTTON });
    fb.button(145, 55, 130, 28, "SCIENTIFIC", if mode == Mode::Scientific { ACCENT } else { BUTTON });
    fb.button(280, 55, 130, 28, "PROGRAMMER", if mode == Mode::Programmer { ACCENT } else { BUTTON });
    fb.rect(10, 100, 400, 78, PANEL);
    fb.text(24, 112, if expression.is_empty() { " " } else { expression }, MUTED, 2);
    fb.text(24, 146, result, TEXT, 2);
    let standard = [
        ["AC", "(", ")", "DIV"], ["7", "8", "9", "MUL"], ["4", "5", "6", "MINUS"],
        ["1", "2", "3", "PLUS"], ["NEG", "0", ".", "="],
    ];
    let scientific = [
        ["sin", "cos", "tan", "DIV"], ["ln", "log", "sqrt", "MUL"], ["(", ")", "^", "MINUS"],
        ["7", "8", "9", "PLUS"], ["4", "5", "6", "="],
    ];
    let keys = if mode == Mode::Scientific { &scientific } else { &standard };
    for (row, key_row) in keys.iter().enumerate() {
        for (col, label) in key_row.iter().enumerate() {
            let color = if ["=", "PLUS", "MINUS", "MUL", "DIV"].contains(label) { ACCENT } else { BUTTON };
            fb.button(col * 100 + 10, row * 60 + 190, 94, 54, label, color);
        }
    }
    fb.text(14, 505, "HISTORY", MUTED, 1);
    if let Some(item) = history.last() {
        let short: String = item.chars().take(48).collect();
        fb.text(14, 522, &short, TEXT, 1);
    }
    fb.text(14, 542, "ESC: quit | ENTER: calculate | BACKSPACE: delete", MUTED, 1);
    if mode == Mode::Programmer {
        let value = expression.parse::<i64>().unwrap_or(0);
        fb.text(290, 115, &format!("HEX {:X}", value), MUTED, 1);
        fb.text(290, 130, &format!("OCT {:o}", value), MUTED, 1);
        fb.text(290, 145, &format!("BIN {:b}", value), MUTED, 1);
    }
}

fn append_key(expr: &mut String, key: u32) -> bool {
    match key {
        0x30..=0x39 => expr.push(char::from_u32(key).unwrap()),
        0x2e => expr.push('.'),
        0x2b => expr.push('+'),
        0x2d => expr.push('-'),
        0x2a => expr.push('*'),
        0x2f => expr.push('/'),
        0x28 => expr.push('('),
        0x29 => expr.push(')'),
        0xff08 => { expr.pop(); }
        0xff0d => return true,
        _ => {}
    }
    false
}

fn main() -> Result<(), Box<dyn Error>> {
    let (conn, screen_num) = x11rb::connect(None)?;
    let screen = &conn.setup().roots[screen_num];
    let out = Out::detect(&conn, screen_num)?;
    let max_request = conn.maximum_request_bytes();
    let window = conn.generate_id()?;
    let gc = conn.generate_id()?;
    conn.create_window(
        out.depth, window, screen.root, 0, 0, W as u16, H as u16, 0,
        WindowClass::INPUT_OUTPUT, screen.root_visual,
        &CreateWindowAux::new().background_pixel(screen.black_pixel)
            .event_mask(EventMask::EXPOSURE | EventMask::KEY_PRESS | EventMask::BUTTON_PRESS | EventMask::STRUCTURE_NOTIFY),
    )?;
    conn.create_gc(gc, window, &CreateGCAux::new())?;
    conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_NAME, AtomEnum::STRING, b"RPI Calculator")?;
    conn.change_property8(
        PropMode::REPLACE, window, AtomEnum::WM_CLASS, AtomEnum::STRING,
        b"rpi-calculator\0RpiCalculator\0",
    )?;

    // ICCCM WM_HINTS: accept keyboard input and start in the normal state.
    let wm_hints = conn.intern_atom(false, b"WM_HINTS")?.reply()?.atom;
    conn.change_property32(
        PropMode::REPLACE, window, wm_hints, wm_hints,
        &[1 | 2, 1, 1, 0, 0, 0, 0, 0, 0],
    )?;

    // Keep the designed calculator size as the minimum; larger windows remain resizable.
    let size_hints = conn.intern_atom(false, b"WM_SIZE_HINTS")?.reply()?.atom;
    let normal_hints = conn.intern_atom(false, b"WM_NORMAL_HINTS")?.reply()?.atom;
    conn.change_property32(
        PropMode::REPLACE, window, normal_hints, size_hints,
        &[1 << 4, 0, 0, W as u32, H as u32, W as u32, H as u32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    )?;

    let protocols = conn.intern_atom(false, b"WM_PROTOCOLS")?.reply()?.atom;
    let delete = conn.intern_atom(false, b"WM_DELETE_WINDOW")?.reply()?.atom;
    conn.change_property32(PropMode::REPLACE, window, protocols, AtomEnum::ATOM, &[delete])?;

    let net_type = conn.intern_atom(false, b"_NET_WM_WINDOW_TYPE")?.reply()?.atom;
    let net_normal = conn.intern_atom(false, b"_NET_WM_WINDOW_TYPE_NORMAL")?.reply()?.atom;
    conn.change_property32(PropMode::REPLACE, window, net_type, AtomEnum::ATOM, &[net_normal])?;
    conn.map_window(window)?;
    conn.flush()?;

    let setup = conn.setup();
    let first = setup.min_keycode;
    let count = setup.max_keycode - first + 1;
    let mapping = conn.get_keyboard_mapping(first, count)?.reply()?;
    let per = mapping.keysyms_per_keycode as usize;
    let mut fb = Fb::new();
    let mut expression = String::new();
    let mut result = "0".to_string();
    let mut history: Vec<String> = Vec::new();
    let mut mode = Mode::Standard;
    let mut window_width = W as u16;
    let mut window_height = H as u16;
    let mut running = true;

    while running {
        let event = conn.wait_for_event()?;
        match event {
            Event::ClientMessage(m) if m.data.as_data32()[0] == delete => running = false,
            Event::DestroyNotify(_) => running = false,
            Event::ConfigureNotify(c) => {
                window_width = c.width.max(W as u16);
                window_height = c.height.max(H as u16);
            }
            Event::KeyPress(k) => {
                let offset = k.detail.saturating_sub(first) as usize * per;
                let sym = mapping.keysyms.get(offset).copied().unwrap_or(0);
                let shifted = (u16::from(k.state) & u16::from(KeyButMask::SHIFT)) != 0;
                let sym = if shifted && per > 1 { mapping.keysyms.get(offset + 1).copied().unwrap_or(sym) } else { sym };
                if sym == 0xff1b { running = false; }
                else if append_key(&mut expression, sym) {
                    let normalized = expression.replace('×', "*").replace('÷', "/").replace('−', "-");
                    result = calculate(&normalized);
                    if !expression.is_empty() { history.push(format!("{} = {}", expression, result)); }
                    expression.clear();
                }
            }
            Event::ButtonPress(b) => {
                let Some((mx, my)) = to_surface((window_width, window_height), b.event_x, b.event_y)
                else { continue };
                if my < 85 {
                    mode = if mx < 140 { Mode::Standard } else if mx < 280 { Mode::Scientific } else { Mode::Programmer };
                } else if (190..490).contains(&my) && mx < W {
                    let col = mx / 100;
                    let row = (my - 190) / 60;
                    if col < 4 && row < 5 {
                        let standard = [
                            ["AC", "(", ")", "DIV"], ["7", "8", "9", "MUL"], ["4", "5", "6", "MINUS"],
                            ["1", "2", "3", "PLUS"], ["NEG", "0", ".", "="],
                        ];
                        let scientific = [
                            ["sin", "cos", "tan", "DIV"], ["ln", "log", "sqrt", "MUL"], ["(", ")", "^", "MINUS"],
                            ["7", "8", "9", "PLUS"], ["4", "5", "6", "="],
                        ];
                        let label = if mode == Mode::Scientific { scientific[row][col] } else { standard[row][col] };
                        match label {
                            "AC" => { expression.clear(); result = "0".into(); }
                            "=" => {
                                let normalized = expression.replace('×', "*").replace('÷', "/").replace('−', "-");
                                result = calculate(&normalized);
                                if !expression.is_empty() { history.push(format!("{} = {}", expression, result)); }
                                expression.clear();
                            }
                            "NEG" => if expression.starts_with('-') { expression.remove(0); } else { expression.insert(0, '-'); },
                            "sin" | "cos" | "tan" | "ln" | "log" | "sqrt" => { expression.push_str(label); expression.push('('); }
                            "MUL" => expression.push('*'),
                            "DIV" => expression.push('/'),
                            "MINUS" => expression.push('-'),
                            "PLUS" => expression.push('+'),
                            _ => expression.push_str(label),
                        }
                    }
                }
            }
            _ => {}
        }
        draw(&mut fb, mode, &expression, &result, &history);
        present(&conn, window, gc, &fb, out, max_request, (window_width, window_height))?;
    }
    let _ = conn.free_gc(gc);
    let _ = conn.destroy_window(window);
    let _ = conn.flush();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{calculate, to_surface, Out, H, W};

    #[test]
    fn evaluates_basic_arithmetic() { assert_eq!(calculate("2+3*4"), "14"); }
    #[test]
    fn evaluates_parentheses() { assert_eq!(calculate("(2+3)*4"), "20"); }
    #[test]
    fn reports_invalid_expression() { assert_eq!(calculate("2+"), "Invalid expression"); }

    #[test]
    fn maps_clicks_in_default_window() {
        assert_eq!(to_surface((W as u16, H as u16), 50, 277), Some((50, 277)));
    }
    #[test]
    fn maps_clicks_in_maximized_window() {
        assert_eq!(to_surface((1024, 723), 302 + 50, 81 + 277), Some((50, 277)));
        assert_eq!(to_surface((1024, 723), 50, 277), None);
        assert_eq!(to_surface((1024, 723), 302 + W as i16, 100), None);
    }

    #[test]
    fn converts_rgb_to_rgb565_little_endian() {
        let out = Out { depth: 16, bpp: 16, pad: 32, rmask: 0xf800, gmask: 0x07e0, bmask: 0x001f, msb_first: false };
        let mut bytes = Vec::new();
        out.convert_row(&[0xff0000, 0x00ff00, 0x0000ff], &mut bytes);
        assert_eq!(&bytes[..6], &[0x00, 0xf8, 0xe0, 0x07, 0x1f, 0x00]);
        assert_eq!(bytes.len(), 8);
    }

    #[test]
    fn converts_rgb_to_rgb565_big_endian() {
        let out = Out { depth: 16, bpp: 16, pad: 32, rmask: 0xf800, gmask: 0x07e0, bmask: 0x001f, msb_first: true };
        let mut bytes = Vec::new();
        out.convert_row(&[0xff0000], &mut bytes);
        assert_eq!(&bytes[..2], &[0xf8, 0x00]);
    }
}
