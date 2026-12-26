//! Layout and drawing of the calculator window.

use crate::calc::{Angle, Base, Calc, Error, Fun, Key, Op};
use crate::draw::{Canvas, Fonts, Rect, DARK, FACE, HILITE, LIGHT, LINE_H, SHADOW};
use crate::region::Marks;

const BLUE: u32 = 0x5a1030;
const RED: u32 = 0xb8143c;
const MAROON: u32 = 0xb8143c;
const NAVY: u32 = 0x5a1030;
const PURPLE: u32 = 0x1f5a2a;

const MARGIN: i32 = 10;
const BUTTON_W: i32 = 34;
const BUTTON_H: i32 = 26;
const STEP_X: i32 = BUTTON_W + 5;
const STEP_Y: i32 = BUTTON_H + 5;
/// Extra space between groups of buttons.
const GROUP: i32 = 6;
const MENU_H: i32 = 19;
const ITEM_H: i32 = 19;
const MENU_W: i32 = 170;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Copy,
    Paste,
    Standard,
    Scientific,
    About,
}

struct Item {
    label: &'static str,
    shortcut: &'static str,
    action: Action,
}

const fn item(label: &'static str, shortcut: &'static str, action: Action) -> Item {
    Item {
        label,
        shortcut,
        action,
    }
}

const MENUS: [(&str, &[Item]); 3] = [
    (
        "Sunting",
        &[
            item("Salin", "Ctrl+C", Action::Copy),
            item("Tempel", "Ctrl+V", Action::Paste),
        ],
    ),
    (
        "Tampilan",
        &[
            item("Standar", "", Action::Standard),
            item("Ilmiah", "", Action::Scientific),
        ],
    ),
    (
        "Bantuan",
        &[item("Tentang Ruztpi Calculator", "F1", Action::About)],
    ),
];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Button(u32),
    Radio,
    Check,
}

struct Widget {
    r: Rect,
    label: &'static str,
    key: Key,
    kind: Kind,
}

/// What a mouse button is held down on.
#[derive(Clone, Copy, PartialEq)]
enum Grab {
    Widget(usize),
    Menu,
    Ok,
}

pub struct Ui {
    pub calc: Calc,
    pub canvas: Canvas,
    fonts: Fonts,
    scientific: bool,
    widgets: Vec<Widget>,
    groups: Vec<Rect>,
    grab: Option<Grab>,
    /// The pointer is still over the widget that was pressed.
    inside: bool,
    /// Open menu and its selected item.
    menu: Option<(usize, Option<usize>)>,
    about: bool,
    /// Decimal and digit grouping marks of the chosen region.
    marks: Marks,
}

impl Ui {
    pub fn new(fonts: Fonts) -> Self {
        let mut ui = Ui {
            calc: Calc::new(),
            canvas: Canvas::new(1, 1),
            fonts,
            scientific: false,
            widgets: Vec::new(),
            groups: Vec::new(),
            grab: None,
            inside: false,
            menu: None,
            about: false,
            marks: Marks::default(),
        };
        ui.layout();
        ui
    }

    /// Show numbers with these marks from now on.
    /// The number on the display, for the clipboard.
    pub fn copy(&self) -> String {
        if self.calc.base == Base::Dec {
            self.marks.copied(&self.calc.copy())
        } else {
            self.calc.copy()
        }
    }

    /// Take a pasted number. Returns false when it is not one.
    pub fn paste(&mut self, text: &str) -> bool {
        if self.calc.base == Base::Dec {
            self.calc.paste(&self.marks.pasted(text))
        } else {
            self.calc.paste(text)
        }
    }

    /// Show numbers with these marks from now on.
    pub fn set_marks(&mut self, marks: Marks) {
        self.marks = marks;
        self.layout();
    }

    pub fn scientific(&self) -> bool {
        self.scientific
    }

    pub fn size(&self) -> (i32, i32) {
        (self.canvas.w, self.canvas.h)
    }

    pub fn set_scientific(&mut self, on: bool) {
        if self.scientific != on {
            self.scientific = on;
            self.calc.set_scientific(on);
            self.layout();
        }
    }

    pub fn show_about(&mut self) {
        self.about = true;
    }

    fn button(&mut self, x: i32, y: i32, w: i32, label: &'static str, key: Key, color: u32) {
        let r = Rect::new(x, y, w, BUTTON_H);
        self.widgets.push(Widget {
            r,
            label,
            key,
            kind: Kind::Button(color),
        });
    }

    /// Backspace, CE and C, right-aligned at `right`.
    fn clear_row(&mut self, right: i32, y: i32) {
        let row = [
            (0, 72, "Backspace", Key::Back),
            (77, 54, "CE", Key::ClearEntry),
            (136, 54, "C", Key::Clear),
        ];
        for (x, w, label, key) in row {
            self.button(right - 190 + x, y, w, label, key, MAROON);
        }
    }

    fn memory_column(&mut self, x: i32, y: i32) {
        let keys = [
            ("MC", Key::MemClear),
            ("MR", Key::MemRecall),
            ("MS", Key::MemStore),
            ("M+", Key::MemAdd),
        ];
        for (i, (label, key)) in keys.into_iter().enumerate() {
            self.button(x, y + i as i32 * STEP_Y, BUTTON_W, label, key, RED);
        }
    }

    /// Digits and the four operators, shared by both views.
    fn keypad(&mut self, x: i32, y: i32) {
        const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
        for (i, label) in DIGITS.into_iter().enumerate() {
            let n = i as i32;
            let (col, row) = if n == 0 {
                (0, 3)
            } else {
                ((n - 1) % 3, 2 - (n - 1) / 3)
            };
            self.button(
                x + col * STEP_X,
                y + row * STEP_Y,
                BUTTON_W,
                label,
                Key::Digit(i as u8),
                BLUE,
            );
        }
        let last = y + 3 * STEP_Y;
        self.button(x + STEP_X, last, BUTTON_W, "+/-", Key::Sign, BLUE);
        let point = if self.marks.decimal == ',' { "," } else { "." };
        self.button(x + 2 * STEP_X, last, BUTTON_W, point, Key::Point, BLUE);
        let ops = [
            ("/", Op::Div),
            ("*", Op::Mul),
            ("-", Op::Sub),
            ("+", Op::Add),
        ];
        for (i, (label, op)) in ops.into_iter().enumerate() {
            self.button(
                x + 3 * STEP_X,
                y + i as i32 * STEP_Y,
                BUTTON_W,
                label,
                Key::Op(op),
                RED,
            );
        }
    }

    /// Buttons in rows of `cols`.
    fn grid(&mut self, x: i32, y: i32, cols: usize, color: u32, keys: &[(&'static str, Key)]) {
        for (i, &(label, key)) in keys.iter().enumerate() {
            let (col, row) = ((i % cols) as i32, (i / cols) as i32);
            self.button(
                x + col * STEP_X,
                y + row * STEP_Y,
                BUTTON_W,
                label,
                key,
                color,
            );
        }
    }

    /// Radio buttons or check boxes in a frame.
    fn options(&mut self, r: Rect, kind: Kind, keys: &[(&'static str, Key)]) {
        self.groups.push(r);
        let w = (r.w - 8) / keys.len() as i32;
        for (i, &(label, key)) in keys.iter().enumerate() {
            let r = Rect::new(r.x + 6 + i as i32 * w, r.y + 3, w, r.h - 6);
            self.widgets.push(Widget {
                r,
                label,
                key,
                kind,
            });
        }
    }

    fn layout(&mut self) {
        self.widgets.clear();
        self.groups.clear();
        self.grab = None;
        let first = MENU_H + 39;
        if !self.scientific {
            let pad = MARGIN + STEP_X + GROUP;
            let right = pad + 5 * STEP_X - 5;
            self.clear_row(right, first);
            let y = first + STEP_Y;
            self.memory_column(MARGIN, y);
            self.keypad(pad, y);
            self.grid(
                pad + 4 * STEP_X,
                y,
                1,
                NAVY,
                &[
                    ("sqrt", Key::Fun(Fun::Sqrt)),
                    ("%", Key::Percent),
                    ("1/x", Key::Fun(Fun::Recip)),
                ],
            );
            self.button(
                pad + 4 * STEP_X,
                y + 3 * STEP_Y,
                BUTTON_W,
                "=",
                Key::Equals,
                RED,
            );
            self.canvas = Canvas::new(right + MARGIN, y + 4 * STEP_Y - 5 + MARGIN);
            return;
        }

        let mem = MARGIN + 3 * STEP_X + GROUP;
        let pad = mem + STEP_X + GROUP;
        let right = pad + 6 * STEP_X - 5;
        self.options(
            Rect::new(MARGIN, first, 203, BUTTON_H),
            Kind::Radio,
            &[
                ("Hex", Key::Base(Base::Hex)),
                ("Dec", Key::Base(Base::Dec)),
                ("Oct", Key::Base(Base::Oct)),
                ("Bin", Key::Base(Base::Bin)),
            ],
        );
        let units = if self.calc.base == Base::Dec {
            [
                ("Deg", Key::Angle(Angle::Deg)),
                ("Rad", Key::Angle(Angle::Rad)),
                ("Grad", Key::Angle(Angle::Grad)),
            ]
        } else {
            [
                ("Dword", Key::Word(32)),
                ("Word", Key::Word(16)),
                ("Byte", Key::Word(8)),
            ]
        };
        self.options(
            Rect::new(MARGIN + 209, first, right - MARGIN - 209, BUTTON_H),
            Kind::Radio,
            &units,
        );
        let y = first + STEP_Y;
        let flags = [("Inv", Key::Inv), ("Hyp", Key::Hyp)];
        self.options(
            Rect::new(MARGIN, y, 3 * STEP_X - 5, BUTTON_H),
            Kind::Check,
            &flags,
        );
        self.clear_row(right, y);

        let y = y + STEP_Y;
        let f = Key::Fun;
        self.grid(
            MARGIN,
            y,
            3,
            PURPLE,
            &[
                ("F-E", Key::Fe),
                ("(", Key::Open),
                (")", Key::Close),
                ("dms", f(Fun::Dms)),
                ("Exp", Key::Exp),
                ("ln", f(Fun::Ln)),
                ("sin", f(Fun::Sin)),
                ("x^y", Key::Op(Op::Pow)),
                ("log", f(Fun::Log)),
                ("cos", f(Fun::Cos)),
                ("x^3", f(Fun::Cube)),
                ("n!", f(Fun::Fact)),
                ("tan", f(Fun::Tan)),
                ("x^2", f(Fun::Square)),
                ("1/x", f(Fun::Recip)),
            ],
        );
        self.memory_column(mem, y);
        self.button(mem, y + 4 * STEP_Y, BUTTON_W, "pi", Key::Pi, NAVY);
        self.keypad(pad, y);
        self.grid(
            pad + 4 * STEP_X,
            y,
            2,
            RED,
            &[
                ("Mod", Key::Op(Op::Mod)),
                ("And", Key::Op(Op::And)),
                ("Or", Key::Op(Op::Or)),
                ("Xor", Key::Op(Op::Xor)),
                ("Lsh", Key::Op(Op::Lsh)),
                ("Not", f(Fun::Not)),
                ("=", Key::Equals),
                ("Int", f(Fun::Int)),
            ],
        );
        let letters = ["A", "B", "C", "D", "E", "F"];
        for (i, label) in letters.into_iter().enumerate() {
            let x = pad + i as i32 * STEP_X;
            self.button(
                x,
                y + 4 * STEP_Y,
                BUTTON_W,
                label,
                Key::Digit(10 + i as u8),
                BLUE,
            );
        }
        self.canvas = Canvas::new(right + MARGIN, y + 5 * STEP_Y - 5 + MARGIN);
    }

    pub fn key(&mut self, key: Key) {
        let base = self.calc.base;
        self.calc.press(key);
        if (self.calc.base == Base::Dec) != (base == Base::Dec) {
            self.layout();
        }
    }

    fn title_rect(&mut self, index: usize) -> Rect {
        let mut x = 0;
        for (label, _) in &MENUS[..index] {
            x += self.fonts.width(label) + 14;
        }
        Rect::new(x, 0, self.fonts.width(MENUS[index].0) + 14, MENU_H)
    }

    fn popup_rect(&mut self, index: usize) -> Rect {
        let title = self.title_rect(index);
        let x = title.x.min(self.canvas.w - MENU_W);
        Rect::new(x, MENU_H, MENU_W, MENUS[index].1.len() as i32 * ITEM_H + 6)
    }

    fn title_at(&mut self, x: i32, y: i32) -> Option<usize> {
        (0..MENUS.len()).find(|&i| self.title_rect(i).contains(x, y))
    }

    fn item_at(&mut self, x: i32, y: i32) -> Option<usize> {
        let (index, _) = self.menu?;
        let r = self.popup_rect(index);
        let i = (y - r.y - 3).div_euclid(ITEM_H);
        let ok = r.contains(x, y) && (0..MENUS[index].1.len() as i32).contains(&i);
        ok.then_some(i as usize)
    }

    fn about_rect(&self) -> Rect {
        let (w, h) = (228, 126);
        Rect::new((self.canvas.w - w) / 2, (self.canvas.h - h) / 2, w, h)
    }

    fn ok_rect(&self) -> Rect {
        let r = self.about_rect();
        Rect::new(r.x + (r.w - 75) / 2, r.y + r.h - 34, 75, 24)
    }

    pub fn press(&mut self, x: i32, y: i32) {
        self.inside = true;
        self.grab = None;
        if self.about {
            self.grab = self.ok_rect().contains(x, y).then_some(Grab::Ok);
            return;
        }
        if let Some(i) = self.title_at(x, y) {
            let was_open = self.menu.is_some_and(|m| m.0 == i);
            self.menu = (!was_open).then_some((i, None));
            self.grab = self.menu.map(|_| Grab::Menu);
            return;
        }
        if self.menu.is_some() {
            let item = self.item_at(x, y);
            if let (Some(m), true) = (&mut self.menu, item.is_some()) {
                m.1 = item;
                self.grab = Some(Grab::Menu);
            } else {
                self.menu = None;
            }
            return;
        }
        let hit = self.widgets.iter().position(|w| w.r.contains(x, y));
        self.grab = hit
            .filter(|&i| self.calc.enabled(self.widgets[i].key))
            .map(Grab::Widget);
    }

    /// Returns true when something on the screen changed.
    pub fn motion(&mut self, x: i32, y: i32) -> bool {
        if let Some((index, selected)) = self.menu {
            let mut new = (index, self.item_at(x, y));
            if let Some(i) = self.title_at(x, y) {
                new = (i, None);
            }
            self.menu = Some(new);
            return new != (index, selected);
        }
        let inside = match self.grab {
            Some(Grab::Widget(i)) => self.widgets[i].r.contains(x, y),
            Some(Grab::Ok) => self.ok_rect().contains(x, y),
            _ => return false,
        };
        std::mem::replace(&mut self.inside, inside) != inside
    }

    pub fn release(&mut self, x: i32, y: i32) -> Option<Action> {
        self.motion(x, y);
        match self.grab.take()? {
            Grab::Widget(i) if self.inside => self.key(self.widgets[i].key),
            Grab::Ok if self.inside => self.about = false,
            Grab::Menu => return self.choose(),
            _ => {}
        }
        None
    }

    fn choose(&mut self) -> Option<Action> {
        let (index, selected) = self.menu?;
        let action = MENUS[index].1[selected?].action;
        self.menu = None;
        Some(action)
    }

    /// Open the menu whose name starts with `letter`; `None` opens the first one.
    pub fn open_menu(&mut self, letter: Option<char>) -> bool {
        let index = match letter {
            None => Some(0),
            Some(c) => MENUS
                .iter()
                .position(|m| m.0.starts_with(c.to_ascii_uppercase())),
        };
        if let (Some(i), false) = (index, self.about) {
            self.menu = Some((i, Some(0)));
        }
        index.is_some()
    }

    /// True while a menu or the about box takes the keyboard.
    pub fn modal(&self) -> bool {
        self.about || self.menu.is_some()
    }

    pub fn close_modal(&mut self) {
        self.about = false;
        self.menu = None;
        self.grab = None;
    }

    /// Enter in a menu or the about box.
    pub fn accept(&mut self) -> Option<Action> {
        if self.about {
            self.close_modal();
        }
        self.choose()
    }

    /// Arrow keys in a menu.
    pub fn navigate(&mut self, dx: i32, dy: i32) {
        let Some((index, selected)) = self.menu else {
            return;
        };
        if dx != 0 {
            let next = (index as i32 + dx).rem_euclid(MENUS.len() as i32) as usize;
            self.menu = Some((next, Some(0)));
        } else {
            let start = if dy > 0 { -1 } else { 0 };
            let at = selected.map_or(start, |s| s as i32) + dy;
            let next = at.rem_euclid(MENUS[index].1.len() as i32) as usize;
            self.menu = Some((index, Some(next)));
        }
    }

    fn checked(&self, key: Key) -> bool {
        match key {
            Key::Base(b) => self.calc.base == b,
            Key::Angle(a) => self.calc.angle == a,
            Key::Word(w) => self.calc.word == w,
            Key::Inv => self.calc.inv,
            Key::Hyp => self.calc.hyp,
            _ => false,
        }
    }

    pub fn draw(&mut self) {
        let all = Rect::new(0, 0, self.canvas.w, self.canvas.h);
        self.canvas.fill(all, FACE);
        self.canvas.fill(Rect::new(0, MENU_H, all.w, 1), SHADOW);
        self.canvas.fill(Rect::new(0, MENU_H + 1, all.w, 1), LIGHT);
        self.draw_display();
        for &g in &self.groups {
            self.canvas.etched(g);
        }
        for i in 0..self.widgets.len() {
            self.draw_widget(i);
        }
        self.draw_menus();
        if self.about {
            self.draw_about();
        }
    }

    fn draw_display(&mut self) {
        let r = Rect::new(MARGIN, MENU_H + 9, self.canvas.w - 2 * MARGIN, 23);
        self.canvas.field(r, LIGHT);
        let text = match self.calc.error {
            Some(Error::DivideByZero) => "Tidak bisa membagi dengan nol.".to_string(),
            Some(Error::Invalid) => "Masukan tidak valid.".to_string(),
            Some(Error::Overflow) => "Hasil terlalu besar.".to_string(),
            None if self.calc.base == Base::Dec => self.marks.show(&self.calc.display()),
            None => self.calc.display(),
        };
        let x = r.x + r.w - 6 - self.fonts.width(&text);
        self.fonts.text(&mut self.canvas, x, r.y + 5, &text, DARK);

        // Indicators: a number in memory and, in the scientific view, open parentheses.
        let memory = if self.calc.memory != 0.0 { "M" } else { "" };
        let y = MENU_H + 39;
        if self.scientific {
            let x = MARGIN + 3 * STEP_X + GROUP;
            let depth = match self.calc.depth() {
                0 => String::new(),
                n => format!("(={n}"),
            };
            self.indicator(x, y + STEP_Y, &depth);
            self.indicator(x + STEP_X + GROUP, y + STEP_Y, memory);
        } else {
            self.indicator(MARGIN, y, memory);
        }
    }

    fn indicator(&mut self, x: i32, y: i32, text: &str) {
        let r = Rect::new(x + 2, y, BUTTON_W - 6, BUTTON_H);
        self.canvas.sunken(r);
        self.centred(r, text, DARK);
    }

    fn centred(&mut self, r: Rect, text: &str, color: u32) {
        let x = r.x + (r.w - self.fonts.width(text)) / 2;
        self.fonts
            .text(&mut self.canvas, x, r.y + (r.h - LINE_H) / 2, text, color);
    }

    fn draw_widget(&mut self, i: usize) {
        let Widget {
            r,
            label,
            key,
            kind,
        } = self.widgets[i];
        let enabled = self.calc.enabled(key);
        let down = self.inside && self.grab == Some(Grab::Widget(i));
        let mid = r.y + r.h / 2;
        let text = match kind {
            Kind::Button(_) => {
                if down {
                    self.canvas.pressed(r);
                } else {
                    self.canvas.raised(r);
                }
                let d = i32::from(down);
                Rect::new(r.x + d, r.y + d, r.w, r.h)
            }
            Kind::Radio => {
                self.canvas.radio(
                    r.x,
                    mid - 6,
                    self.checked(key),
                    if down { FACE } else { LIGHT },
                );
                Rect::new(r.x + 16, r.y, self.fonts.width(label), r.h)
            }
            Kind::Check => {
                let inside = if down { FACE } else { LIGHT };
                self.canvas
                    .check(Rect::new(r.x, mid - 6, 13, 13), self.checked(key), inside);
                Rect::new(r.x + 17, r.y, self.fonts.width(label), r.h)
            }
        };
        if enabled {
            let color = if let Kind::Button(c) = kind { c } else { DARK };
            self.centred(text, label, color);
        } else {
            self.centred(
                Rect::new(text.x + 1, text.y + 1, text.w, text.h),
                label,
                LIGHT,
            );
            self.centred(text, label, SHADOW);
        }
    }

    fn draw_menus(&mut self) {
        for (i, (label, _)) in MENUS.iter().enumerate() {
            let r = self.title_rect(i);
            let open = self.menu.is_some_and(|m| m.0 == i);
            if open {
                self.canvas.fill(r, HILITE);
            }
            let color = if open { LIGHT } else { DARK };
            self.centred(r, label, color);
            // The underlined letter opens the menu together with Alt.
            let w = self.fonts.width(&label[..1]);
            self.canvas.fill(Rect::new(r.x + 7, r.y + 15, w, 1), color);
        }
        let Some((index, selected)) = self.menu else {
            return;
        };
        let r = self.popup_rect(index);
        self.canvas.fill(r, FACE);
        self.canvas.raised(r);
        for (i, item) in MENUS[index].1.iter().enumerate() {
            let row = Rect::new(r.x + 3, r.y + 3 + i as i32 * ITEM_H, r.w - 6, ITEM_H);
            let on = selected == Some(i);
            if on {
                self.canvas.fill(row, HILITE);
            }
            let color = if on { LIGHT } else { DARK };
            let y = row.y + (ITEM_H - LINE_H) / 2;
            self.fonts
                .text(&mut self.canvas, row.x + 18, y, item.label, color);
            let x = row.x + row.w - 10 - self.fonts.width(item.shortcut);
            self.fonts
                .text(&mut self.canvas, x, y, item.shortcut, color);
            let current = match item.action {
                Action::Standard => !self.scientific,
                Action::Scientific => self.scientific,
                _ => false,
            };
            if current {
                self.canvas.dot(row.x + 6, row.y + 7, color);
            }
        }
    }

    fn draw_about(&mut self) {
        let r = self.about_rect();
        self.canvas.fill(r, FACE);
        self.canvas.raised(r);
        let title = Rect::new(r.x + 3, r.y + 3, r.w - 6, 18);
        self.canvas.fill(title, HILITE);
        self.fonts.text(
            &mut self.canvas,
            title.x + 5,
            title.y + 2,
            "Tentang Ruztpi Calculator",
            LIGHT,
        );
        icon(&mut self.canvas, r.x + 16, r.y + 38);
        let lines = [
            "Ruztpi Calculator",
            concat!("Versi ", env!("CARGO_PKG_VERSION")),
        ];
        for (i, line) in lines.into_iter().enumerate() {
            self.fonts.text(
                &mut self.canvas,
                r.x + 64,
                r.y + 38 + i as i32 * 18,
                line,
                DARK,
            );
        }
        let ok = self.ok_rect();
        if self.inside && self.grab == Some(Grab::Ok) {
            self.canvas.pressed(ok);
        } else {
            self.canvas.raised(ok);
        }
        self.centred(ok, "OK", DARK);
    }
}

/// A 32x32 calculator.
fn icon(c: &mut Canvas, x: i32, y: i32) {
    let body = Rect::new(x + 4, y, 24, 32);
    c.fill(body, FACE);
    c.raised(body);
    c.field(Rect::new(x + 8, y + 4, 16, 7), 0xc0e0c0);
    for row in 0..4 {
        for col in 0..4 {
            let color = if col == 3 { RED } else { NAVY };
            c.fill(Rect::new(x + 8 + col * 4, y + 13 + row * 4, 3, 3), color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(ui: &mut Ui, label: &str) {
        let r = ui.widgets.iter().find(|w| w.label == label).expect(label).r;
        ui.press(r.x + r.w / 2, r.y + r.h / 2);
        ui.release(r.x + r.w / 2, r.y + r.h / 2);
    }

    fn ui() -> Ui {
        Ui::new(Fonts::load().expect("the tests need DejaVu Sans"))
    }

    #[test]
    fn widgets_do_not_overlap_and_stay_inside() {
        let mut ui = ui();
        for scientific in [false, true] {
            ui.set_scientific(scientific);
            let (w, h) = ui.size();
            for (i, a) in ui.widgets.iter().enumerate() {
                assert!(
                    a.r.x >= 0 && a.r.x + a.r.w <= w && a.r.y + a.r.h <= h,
                    "{}",
                    a.label
                );
                for b in &ui.widgets[i + 1..] {
                    let apart = a.r.x + a.r.w <= b.r.x
                        || b.r.x + b.r.w <= a.r.x
                        || a.r.y + a.r.h <= b.r.y
                        || b.r.y + b.r.h <= a.r.y;
                    assert!(apart, "{} and {}", a.label, b.label);
                }
            }
        }
    }

    #[test]
    fn labels_fit_their_buttons() {
        let mut ui = ui();
        for (scientific, base) in [(false, Base::Dec), (true, Base::Dec), (true, Base::Hex)] {
            ui.set_scientific(scientific);
            ui.key(Key::Base(base));
            for i in 0..ui.widgets.len() {
                let Widget { r, label, kind, .. } = ui.widgets[i];
                let used = ui.fonts.width(label)
                    + if matches!(kind, Kind::Button(_)) {
                        4
                    } else {
                        17
                    };
                assert!(used <= r.w, "{label}: {used} > {}", r.w);
            }
        }
    }

    #[test]
    fn clicking_buttons_calculates() {
        let mut ui = ui();
        for label in ["7", "*", "8", "="] {
            click(&mut ui, label);
        }
        assert_eq!(ui.calc.display(), "56.");
        ui.set_scientific(true);
        click(&mut ui, "Hex");
        assert_eq!(ui.calc.display(), "38");
        click(&mut ui, "Byte");
        assert_eq!(ui.calc.word, 8);
        // Disabled in hexadecimal.
        click(&mut ui, "sin");
        assert_eq!(ui.calc.display(), "38");
    }

    #[test]
    fn releasing_outside_cancels_the_click() {
        let mut ui = ui();
        let r = ui.widgets.iter().find(|w| w.label == "7").unwrap().r;
        ui.press(r.x + 1, r.y + 1);
        ui.release(r.x - 3, r.y + 1);
        assert_eq!(ui.calc.display(), "0.");
    }

    #[test]
    fn menus_by_mouse_and_keyboard() {
        let mut ui = ui();
        let r = ui.title_rect(1);
        ui.press(r.x + 3, 5);
        assert_eq!(ui.release(r.x + 3, 5), None);
        assert!(ui.modal());
        let p = ui.popup_rect(1);
        ui.press(p.x + 20, p.y + 3 + ITEM_H + 5);
        assert_eq!(
            ui.release(p.x + 20, p.y + 3 + ITEM_H + 5),
            Some(Action::Scientific)
        );
        assert!(!ui.modal());
        assert!(ui.open_menu(Some('b')) && !ui.open_menu(Some('q')));
        ui.navigate(1, 0);
        ui.navigate(0, 1);
        assert_eq!(ui.accept(), Some(Action::Paste));
        ui.show_about();
        ui.draw();
        assert_eq!(ui.accept(), None);
        assert!(!ui.modal());
    }
}
