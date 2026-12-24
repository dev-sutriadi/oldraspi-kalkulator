//! Keyboard shortcuts, the same as in the Windows NT calculator.

use crate::calc::{Angle, Base, Fun, Key, Op};
use crate::ui::Action;
use x11rb::protocol::xproto::KeyButMask;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Input {
    None,
    Key(Key),
    Enter,
    Escape,
    Arrow(i32, i32),
    /// Open the menu that starts with this letter, or the first one.
    Menu(Option<char>),
    Action(Action),
}

/// `syms` are the keysyms of one key: plain, shifted, and so on.
pub fn translate(syms: &[u32], state: KeyButMask, scientific: bool, base: Base) -> Input {
    let sym = |i: usize| syms.get(i).copied().unwrap_or(0);
    let held = |mask: KeyButMask| u16::from(state) & u16::from(mask) != 0;
    let shifted = held(KeyButMask::SHIFT);
    // The numeric keypad always types digits, also without Num Lock.
    let keypad = (0xff80..=0xffbf).contains(&sym(1));
    let s = if (shifted || keypad) && sym(1) != 0 {
        sym(1)
    } else {
        sym(0)
    };

    match s {
        0xff0d | 0xff8d => return Input::Enter,
        0xff1b => return Input::Escape,
        0xff51 => return Input::Arrow(-1, 0),
        0xff52 => return Input::Arrow(0, -1),
        0xff53 => return Input::Arrow(1, 0),
        0xff54 => return Input::Arrow(0, 1),
        0xffc7 => return Input::Menu(None),
        0xffbe => return Input::Action(Action::About),
        0xff08 => return Input::Key(Key::Back),
        0xffff => return Input::Key(Key::ClearEntry),
        0xffc6 => return Input::Key(Key::Sign),
        _ => {}
    }
    if (0xffbf..=0xffc5).contains(&s) {
        // F2 to F8.
        let dec = base == Base::Dec;
        return match s - 0xffbe + 1 {
            _ if !scientific => Input::None,
            2 => Input::Key(if dec {
                Key::Angle(Angle::Deg)
            } else {
                Key::Word(32)
            }),
            3 => Input::Key(if dec {
                Key::Angle(Angle::Rad)
            } else {
                Key::Word(16)
            }),
            4 => Input::Key(if dec {
                Key::Angle(Angle::Grad)
            } else {
                Key::Word(8)
            }),
            5 => Input::Key(Key::Base(Base::Hex)),
            6 => Input::Key(Key::Base(Base::Dec)),
            7 => Input::Key(Key::Base(Base::Oct)),
            _ => Input::Key(Key::Base(Base::Bin)),
        };
    }
    let ch = match s {
        // The keypad codes are ASCII with an offset.
        0xffaa..=0xffb9 => char::from((s - 0xff80) as u8),
        0x20..=0x7e => char::from(s as u8).to_ascii_lowercase(),
        _ => return Input::None,
    };
    if held(KeyButMask::CONTROL) {
        return match ch {
            'c' => Input::Action(Action::Copy),
            'v' => Input::Action(Action::Paste),
            'l' => Input::Key(Key::MemClear),
            'r' => Input::Key(Key::MemRecall),
            'm' => Input::Key(Key::MemStore),
            'p' => Input::Key(Key::MemAdd),
            _ => Input::None,
        };
    }
    if held(KeyButMask::MOD1) {
        return Input::Menu(Some(ch));
    }
    let key = match ch {
        '0'..='9' => Key::Digit(ch as u8 - b'0'),
        'a'..='f' if base == Base::Hex => Key::Digit(ch as u8 - b'a' + 10),
        '.' | ',' => Key::Point,
        '+' => Key::Op(Op::Add),
        '-' => Key::Op(Op::Sub),
        '*' => Key::Op(Op::Mul),
        '/' => Key::Op(Op::Div),
        '=' => Key::Equals,
        'r' => Key::Fun(Fun::Recip),
        '@' if !scientific => Key::Fun(Fun::Sqrt),
        '%' if !scientific => Key::Percent,
        _ if !scientific => return Input::None,
        '@' => Key::Fun(Fun::Square),
        '#' => Key::Fun(Fun::Cube),
        '%' => Key::Op(Op::Mod),
        '&' => Key::Op(Op::And),
        '|' => Key::Op(Op::Or),
        '^' => Key::Op(Op::Xor),
        '<' => Key::Op(Op::Lsh),
        '~' => Key::Fun(Fun::Not),
        ';' => Key::Fun(Fun::Int),
        '!' => Key::Fun(Fun::Fact),
        '(' => Key::Open,
        ')' => Key::Close,
        's' => Key::Fun(Fun::Sin),
        'o' => Key::Fun(Fun::Cos),
        't' => Key::Fun(Fun::Tan),
        'n' => Key::Fun(Fun::Ln),
        'l' => Key::Fun(Fun::Log),
        'm' => Key::Fun(Fun::Dms),
        'y' => Key::Op(Op::Pow),
        'x' => Key::Exp,
        'p' => Key::Pi,
        'v' => Key::Fe,
        'i' => Key::Inv,
        'h' => Key::Hyp,
        _ => return Input::None,
    };
    Input::Key(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keypad_works_without_num_lock() {
        assert_eq!(
            translate(&[0xff9c, 0xffb1], 0u16.into(), false, Base::Dec),
            Input::Key(Key::Digit(1))
        );
        assert_eq!(
            translate(&[0xff9f, 0xffae], 0u16.into(), false, Base::Dec),
            Input::Key(Key::Point)
        );
        assert_eq!(
            translate(&[0xffab, 0xffab], 0u16.into(), false, Base::Dec),
            Input::Key(Key::Op(Op::Add))
        );
        assert_eq!(
            translate(&[0xff8d, 0xff8d], 0u16.into(), false, Base::Dec),
            Input::Enter
        );
    }
}
