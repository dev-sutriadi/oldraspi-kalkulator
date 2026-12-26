//! Calculator in the style of Windows NT for Raspberry Pi 1 (X11, CPU rendering).

mod calc;
mod draw;
mod keys;
mod pixels;
mod region;
mod ruztpi;
mod ui;

use draw::{Fonts, FACE};
use keys::Input;
use pixels::Out;
use std::error::Error;
use ui::{Action, Ui};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::properties::{WmHints, WmHintsState, WmSizeHints};
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

type Res<T> = Result<T, Box<dyn Error>>;

const TITLE: &str = "Ruztpi Calculator";

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        CLIPBOARD,
        TARGETS,
        UTF8_STRING,
        WM_DELETE_WINDOW,
        WM_PROTOCOLS,
        _NET_WM_ICON,
        _NET_WM_NAME,
        _NET_WM_PID,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_NORMAL,
        RCALC_PASTE,
    }
}

struct App {
    conn: RustConnection,
    win: Window,
    gc: Gcontext,
    out: Out,
    atoms: Atoms,
    keymap: GetKeyboardMappingReply,
    ui: Ui,
    /// Size of the window. A window manager may make it larger than the calculator.
    size: (i32, i32),
    clipboard: String,
    dirty: bool,
}

/// Top-left corner of the calculator, centred inside the window.
fn offset(window: (i32, i32), surface: (i32, i32)) -> (i32, i32) {
    (
        ((window.0 - surface.0) / 2).max(0),
        ((window.1 - surface.1) / 2).max(0),
    )
}

impl App {
    fn open() -> Res<Self> {
        let (conn, screen_num) = x11rb::connect(None)?;
        let out = Out::detect(&conn, screen_num)?;
        let atoms = Atoms::new(&conn)?.reply()?;
        let mut ui = Ui::new(Fonts::load()?);
        ui.set_marks(region::Marks::load());
        let (w, h) = ui.size();
        let screen = &conn.setup().roots[screen_num];
        let (win, gc) = (conn.generate_id()?, conn.generate_id()?);
        conn.create_window(
            out.depth,
            win,
            screen.root,
            0,
            0,
            w as u16,
            h as u16,
            0,
            WindowClass::INPUT_OUTPUT,
            screen.root_visual,
            &CreateWindowAux::new()
                .background_pixel(out.pixel(FACE))
                .event_mask(
                    EventMask::EXPOSURE
                        | EventMask::KEY_PRESS
                        | EventMask::BUTTON_PRESS
                        | EventMask::BUTTON_RELEASE
                        | EventMask::POINTER_MOTION
                        | EventMask::STRUCTURE_NOTIFY,
                ),
        )?;
        conn.create_gc(gc, win, &CreateGCAux::new().graphics_exposures(0))?;
        let set8 =
            |p: Atom, t: Atom, v: &[u8]| conn.change_property8(PropMode::REPLACE, win, p, t, v);
        set8(
            AtomEnum::WM_CLASS.into(),
            AtomEnum::STRING.into(),
            b"rcalc\0Rcalc\0",
        )?;
        set8(
            AtomEnum::WM_NAME.into(),
            AtomEnum::STRING.into(),
            TITLE.as_bytes(),
        )?;
        set8(atoms._NET_WM_NAME, atoms.UTF8_STRING, TITLE.as_bytes())?;
        let set32 =
            |p, t: AtomEnum, v: &[u32]| conn.change_property32(PropMode::REPLACE, win, p, t, v);
        set32(
            atoms.WM_PROTOCOLS,
            AtomEnum::ATOM,
            &[atoms.WM_DELETE_WINDOW],
        )?;
        set32(atoms._NET_WM_PID, AtomEnum::CARDINAL, &[std::process::id()])?;
        set32(
            atoms._NET_WM_ICON,
            AtomEnum::CARDINAL,
            &ruztpi::net_wm_icon(),
        )?;
        set32(
            atoms._NET_WM_WINDOW_TYPE,
            AtomEnum::ATOM,
            &[atoms._NET_WM_WINDOW_TYPE_NORMAL],
        )?;
        let hints = WmHints {
            input: Some(true),
            initial_state: Some(WmHintsState::Normal),
            ..Default::default()
        };
        hints.set(&conn, win)?;
        let keymap = Self::keymap(&conn)?;
        let app = App {
            conn,
            win,
            gc,
            out,
            atoms,
            keymap,
            ui,
            size: (w, h),
            clipboard: String::new(),
            dirty: true,
        };
        app.fix_size()?;
        app.conn.map_window(win)?;
        Ok(app)
    }

    fn keymap(conn: &RustConnection) -> Res<GetKeyboardMappingReply> {
        let s = conn.setup();
        Ok(conn
            .get_keyboard_mapping(s.min_keycode, s.max_keycode - s.min_keycode + 1)?
            .reply()?)
    }

    /// The window has a fixed size, like the original.
    fn fix_size(&self) -> Res<()> {
        let size = Some(self.ui.size());
        let hints = WmSizeHints {
            min_size: size,
            max_size: size,
            ..Default::default()
        };
        hints.set_normal_hints(&self.conn, self.win)?;
        Ok(())
    }

    fn run(mut self) -> Res<()> {
        loop {
            if self.dirty {
                self.dirty = false;
                self.ui.draw();
                self.present()?;
            }
            self.conn.flush()?;
            // Handle everything that is waiting before drawing again.
            let mut next = Some(self.conn.wait_for_event()?);
            while let Some(event) = next {
                if !self.event(event)? {
                    return Ok(());
                }
                next = self.conn.poll_for_event()?;
            }
        }
    }

    fn present(&self) -> Res<()> {
        let c = &self.ui.canvas;
        let (ox, oy) = offset(self.size, self.ui.size());
        let row_bytes = self.out.row_bytes(c.w as usize);
        let max = self
            .conn
            .maximum_request_bytes()
            .min(65536)
            .saturating_sub(64);
        let rows = (max / row_bytes).max(1);
        let mut data = Vec::with_capacity(rows.min(c.h as usize) * row_bytes);
        for (i, part) in c.px.chunks(rows * c.w as usize).enumerate() {
            data.clear();
            for row in part.chunks(c.w as usize) {
                self.out.convert_row(row, &mut data);
            }
            self.conn.put_image(
                ImageFormat::Z_PIXMAP,
                self.win,
                self.gc,
                c.w as u16,
                (part.len() / c.w as usize) as u16,
                ox as i16,
                (oy + (i * rows) as i32) as i16,
                0,
                self.out.depth,
                &data,
            )?;
        }
        Ok(())
    }

    /// Returns false when the program should end.
    fn event(&mut self, event: Event) -> Res<bool> {
        let (ox, oy) = offset(self.size, self.ui.size());
        let at = |x: i16, y: i16| (i32::from(x) - ox, i32::from(y) - oy);
        match event {
            Event::ClientMessage(m) if m.data.as_data32()[0] == self.atoms.WM_DELETE_WINDOW => {
                return Ok(false);
            }
            Event::DestroyNotify(_) => return Ok(false),
            Event::Expose(_) => self.dirty = true,
            Event::ConfigureNotify(c) => {
                let size = (c.width.into(), c.height.into());
                if size != self.size {
                    self.size = size;
                    self.conn.clear_area(false, self.win, 0, 0, 0, 0)?;
                    self.dirty = true;
                }
            }
            Event::MappingNotify(_) => self.keymap = Self::keymap(&self.conn)?,
            Event::KeyPress(k) => {
                self.dirty = true;
                self.key(&k)?;
            }
            Event::ButtonPress(b) if b.detail == 1 => {
                let (x, y) = at(b.event_x, b.event_y);
                self.ui.press(x, y);
                self.dirty = true;
            }
            Event::ButtonRelease(b) if b.detail == 1 => {
                let (x, y) = at(b.event_x, b.event_y);
                self.dirty = true;
                if let Some(a) = self.ui.release(x, y) {
                    self.action(a, b.time)?;
                }
            }
            Event::MotionNotify(m) => {
                let (x, y) = at(m.event_x, m.event_y);
                self.dirty |= self.ui.motion(x, y);
            }
            Event::SelectionRequest(r) => self.send_clipboard(&r)?,
            Event::SelectionNotify(s) if s.property != x11rb::NONE => {
                let text = self
                    .conn
                    .get_property(true, self.win, s.property, AtomEnum::ANY, 0, 64)?
                    .reply()?
                    .value;
                if !self.ui.paste(&String::from_utf8_lossy(&text)) {
                    self.conn.bell(0)?;
                }
                self.dirty = true;
            }
            _ => {}
        }
        Ok(true)
    }

    fn key(&mut self, k: &KeyPressEvent) -> Res<()> {
        let per = usize::from(self.keymap.keysyms_per_keycode);
        let first = usize::from(k.detail.saturating_sub(self.conn.setup().min_keycode)) * per;
        let syms = self.keymap.keysyms.get(first..first + per).unwrap_or(&[]);
        let input = keys::translate(syms, k.state, self.ui.scientific(), self.ui.calc.base);
        if self.ui.modal() {
            match input {
                Input::Enter => {
                    if let Some(a) = self.ui.accept() {
                        self.action(a, k.time)?;
                    }
                }
                Input::Escape | Input::Menu(None) => self.ui.close_modal(),
                Input::Arrow(dx, dy) => self.ui.navigate(dx, dy),
                Input::Menu(letter) => drop(self.ui.open_menu(letter)),
                _ => {}
            }
            return Ok(());
        }
        match input {
            Input::Key(key) => self.ui.key(key),
            Input::Enter => self.ui.key(calc::Key::Equals),
            Input::Escape => self.ui.key(calc::Key::Clear),
            Input::Menu(letter) => drop(self.ui.open_menu(letter)),
            Input::Action(a) => self.action(a, k.time)?,
            Input::Arrow(..) | Input::None => {}
        }
        Ok(())
    }

    fn action(&mut self, action: Action, time: Timestamp) -> Res<()> {
        match action {
            Action::Copy => {
                self.clipboard = self.ui.copy();
                self.conn
                    .set_selection_owner(self.win, self.atoms.CLIPBOARD, time)?;
            }
            Action::Paste => {
                let a = &self.atoms;
                self.conn.convert_selection(
                    self.win,
                    a.CLIPBOARD,
                    a.UTF8_STRING,
                    a.RCALC_PASTE,
                    time,
                )?;
            }
            Action::Standard | Action::Scientific => {
                self.ui.set_scientific(action == Action::Scientific);
                self.fix_size()?;
                let (w, h) = self.ui.size();
                let size = ConfigureWindowAux::new().width(w as u32).height(h as u32);
                self.conn.configure_window(self.win, &size)?;
            }
            Action::About => self.ui.show_about(),
        }
        Ok(())
    }

    /// Another program pastes the number that was copied here.
    fn send_clipboard(&self, r: &SelectionRequestEvent) -> Res<()> {
        let a = &self.atoms;
        // Old clients leave the property empty and expect the target's name.
        let mut property = if r.property == x11rb::NONE {
            r.target
        } else {
            r.property
        };
        if r.target == a.TARGETS {
            let targets = [a.TARGETS, a.UTF8_STRING, AtomEnum::STRING.into()];
            self.conn.change_property32(
                PropMode::REPLACE,
                r.requestor,
                property,
                AtomEnum::ATOM,
                &targets,
            )?;
        } else if r.target == a.UTF8_STRING || r.target == u32::from(AtomEnum::STRING) {
            let text = self.clipboard.as_bytes();
            self.conn
                .change_property8(PropMode::REPLACE, r.requestor, property, r.target, text)?;
        } else {
            property = x11rb::NONE;
        }
        let reply = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: r.time,
            requestor: r.requestor,
            selection: r.selection,
            target: r.target,
            property,
        };
        self.conn
            .send_event(false, r.requestor, EventMask::NO_EVENT, reply)?;
        Ok(())
    }
}

fn main() -> Res<()> {
    App::open()?.run()
}

#[cfg(test)]
mod tests {
    use super::offset;

    #[test]
    fn calculator_is_centred_in_a_larger_window() {
        assert_eq!(offset((255, 220), (255, 220)), (0, 0));
        assert_eq!(offset((1024, 723), (420, 560)), (302, 81));
        assert_eq!(offset((100, 100), (255, 220)), (0, 0));
    }
}
