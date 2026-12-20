use font8x8::{UnicodeFonts, BASIC_FONTS};
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};

const W: usize = 420;
const H: usize = 560;
const BG: u32 = 0x111827;
const PANEL: u32 = 0x1F2937;
const BUTTON: u32 = 0x374151;
const ACCENT: u32 = 0x2563EB;
const TEXT: u32 = 0xF9FAFB;
const MUTED: u32 = 0x9CA3AF;

#[derive(Clone, Copy, PartialEq)]
enum Mode { Standard, Scientific, Programmer }

fn rect(buf: &mut [u32], x: usize, y: usize, w: usize, h: usize, color: u32) {
    for yy in y..(y + h).min(H) {
        for xx in x..(x + w).min(W) { buf[yy * W + xx] = color; }
    }
}
fn text(buf: &mut [u32], x: usize, y: usize, value: &str, color: u32, scale: usize) {
    let mut ox = x;
    for ch in value.chars() {
        if let Some(glyph) = BASIC_FONTS.get(ch) {
            for (gy, row) in glyph.iter().enumerate() {
                for gx in 0..8 {
                    if row & (1 << gx) != 0 {
                        rect(buf, ox + gx * scale, y + gy * scale, scale, scale, color);
                    }
                }
            }
        }
        ox += 8 * scale;
    }
}
fn button(buf: &mut [u32], x: usize, y: usize, w: usize, h: usize, label: &str, color: u32) {
    rect(buf, x, y, w, h, color);
    let tw = label.chars().count() * 8;
    text(buf, x + w.saturating_sub(tw) / 2, y + h / 2 - 4, label, TEXT, 1);
}
fn calculate(expr: &str) -> String {
    match meval::eval_str(expr) {
        Ok(v) if v.is_finite() => format!("{:.10}", v).trim_end_matches('0').trim_end_matches('.').to_string(),
        Ok(_) => "Error: non-finite".into(),
        Err(_) => "Invalid expression".into(),
    }
}
fn main() {
    let mut window = Window::new("RPI Calculator", W, H, WindowOptions::default())
        .expect("Unable to open calculator window (X11 display required)");
    window.limit_update_rate(Some(std::time::Duration::from_micros(16_600)));
    let mut buffer = vec![BG; W * H];
    let mut expression = String::new();
    let mut result = String::from("0");
    let mut history: Vec<String> = Vec::new();
    let mut mode = Mode::Standard;
    let mut mouse_was_down = false;
    let standard = [
        ["AC", "(", ")", "÷"], ["7", "8", "9", "×"],
        ["4", "5", "6", "−"], ["1", "2", "3", "+"],
        ["±", "0", ".", "="],
    ];
    let scientific = [
        ["sin", "cos", "tan", "÷"], ["ln", "log", "sqrt", "×"],
        ["(", ")", "^", "−"], ["7", "8", "9", "+"],
        ["4", "5", "6", "="],
    ];

    while window.is_open() && !window.is_key_down(Key::Escape) {
        for key in window.get_keys_pressed(KeyRepeat::Yes) {
            match key {
                Key::Key0 | Key::NumPad0 => expression.push('0'),
                Key::Key1 | Key::NumPad1 => expression.push('1'),
                Key::Key2 | Key::NumPad2 => expression.push('2'),
                Key::Key3 | Key::NumPad3 => expression.push('3'),
                Key::Key4 | Key::NumPad4 => expression.push('4'),
                Key::Key5 | Key::NumPad5 => expression.push('5'),
                Key::Key6 | Key::NumPad6 => expression.push('6'),
                Key::Key7 | Key::NumPad7 => expression.push('7'),
                Key::Key8 | Key::NumPad8 => expression.push('8'),
                Key::Key9 | Key::NumPad9 => expression.push('9'),
                Key::Period | Key::NumPadDot => expression.push('.'),
                Key::NumPadPlus => expression.push('+'),
                Key::NumPadMinus => expression.push('-'),
                Key::NumPadAsterisk => expression.push('*'),
                Key::NumPadSlash => expression.push('/'),
                Key::Enter => {
                    let normalized = expression.replace('×', "*").replace('÷', "/").replace('−', "-");
                    result = calculate(&normalized);
                    if !expression.is_empty() { history.push(format!("{} = {}", expression, result)); }
                    expression.clear();
                }
                Key::Backspace => { expression.pop(); }
                _ => {}
            }
        }

        let mouse_down = window.get_mouse_down(MouseButton::Left);
        if mouse_down && !mouse_was_down {
            if let Some((mx, my)) = window.get_mouse_pos(MouseMode::Clamp) {
                let (mx, my) = (mx as usize, my as usize);
                if my < 85 {
                    if mx < 140 { mode = Mode::Standard; }
                    else if mx < 280 { mode = Mode::Scientific; }
                    else { mode = Mode::Programmer; }
                } else if (190..490).contains(&my) {
                    let col = mx / 100;
                    let row = (my - 190) / 60;
                    if col < 4 && row < 5 {
                        let label = if mode == Mode::Scientific { scientific[row][col] } else { standard[row][col] };
                        match label {
                            "AC" => { expression.clear(); result = "0".into(); }
                            "=" => {
                                let normalized = expression.replace('×', "*").replace('÷', "/").replace('−', "-");
                                result = calculate(&normalized);
                                if !expression.is_empty() { history.push(format!("{} = {}", expression, result)); }
                                expression.clear();
                            }
                            "±" => { if expression.starts_with('-') { expression.remove(0); } else { expression.insert(0, '-'); } }
                            "sin" | "cos" | "tan" | "ln" | "log" | "sqrt" => {
                                expression.push_str(label);
                                expression.push('(');
                            }
                            "×" => expression.push('*'),
                            "÷" => expression.push('/'),
                            "−" => expression.push('-'),
                            _ => expression.push_str(label),
                        }
                    }
                }
            }
        }
        mouse_was_down = mouse_down;

        buffer.fill(BG);
        text(&mut buffer, 18, 20, "RPI CALCULATOR", TEXT, 2);
        button(&mut buffer, 10, 55, 130, 28, "STANDARD", if mode == Mode::Standard { ACCENT } else { BUTTON });
        button(&mut buffer, 145, 55, 130, 28, "SCIENTIFIC", if mode == Mode::Scientific { ACCENT } else { BUTTON });
        button(&mut buffer, 280, 55, 130, 28, "PROGRAMMER", if mode == Mode::Programmer { ACCENT } else { BUTTON });
        rect(&mut buffer, 10, 100, 400, 78, PANEL);
        text(&mut buffer, 24, 112, if expression.is_empty() { " " } else { &expression }, MUTED, 2);
        text(&mut buffer, 24, 146, &result, TEXT, 2);
        let keys = if mode == Mode::Scientific { &scientific } else { &standard };
        for row in 0..5 {
            for col in 0..4 {
                let label = keys[row][col];
                let color = if label == "=" || label == "+" || label == "−" || label == "×" || label == "÷" { ACCENT } else { BUTTON };
                button(&mut buffer, col * 100 + 10, row * 60 + 190, 94, 54, label, color);
            }
        }
        text(&mut buffer, 14, 505, "HISTORY", MUTED, 1);
        if let Some(item) = history.last() { text(&mut buffer, 14, 522, item, TEXT, 1); }
        text(&mut buffer, 14, 542, "ESC: quit | ENTER: calculate | BACKSPACE: delete", MUTED, 1);
        if mode == Mode::Programmer {
            let value = expression.parse::<i64>().unwrap_or(0);
            text(&mut buffer, 290, 115, &format!("HEX {:X}", value), MUTED, 1);
            text(&mut buffer, 290, 130, &format!("OCT {:o}", value), MUTED, 1);
            text(&mut buffer, 290, 145, &format!("BIN {:b}", value), MUTED, 1);
        }
        window.update_with_buffer(&buffer, W, H).expect("Display update failed");
    }
}

#[cfg(test)]
mod tests {
    use super::calculate;

    #[test]
    fn evaluates_basic_arithmetic() {
        assert_eq!(calculate("2+3*4"), "14");
    }

    #[test]
    fn evaluates_parentheses() {
        assert_eq!(calculate("(2+3)*4"), "20");
    }

    #[test]
    fn reports_invalid_expression() {
        assert_eq!(calculate("2+"), "Invalid expression");
    }
}
