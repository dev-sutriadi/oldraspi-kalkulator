//! Calculator engine that follows the behaviour of the classic Windows NT calculator.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Base {
    Hex,
    Dec,
    Oct,
    Bin,
}

impl Base {
    fn radix(self) -> u32 {
        match self {
            Base::Hex => 16,
            Base::Dec => 10,
            Base::Oct => 8,
            Base::Bin => 2,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Angle {
    Deg,
    Rad,
    Grad,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    And,
    Or,
    Xor,
    Lsh,
    Pow,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fun {
    Sqrt,
    Recip,
    Sin,
    Cos,
    Tan,
    Ln,
    Log,
    Square,
    Cube,
    Fact,
    Dms,
    Int,
    Not,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Digit(u8),
    Point,
    Sign,
    Exp,
    Back,
    ClearEntry,
    Clear,
    Op(Op),
    Fun(Fun),
    Percent,
    Pi,
    Equals,
    Open,
    Close,
    MemClear,
    MemRecall,
    MemStore,
    MemAdd,
    Base(Base),
    Angle(Angle),
    /// Word size in bits for hexadecimal, octal and binary numbers.
    Word(u32),
    Inv,
    Hyp,
    Fe,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    DivideByZero,
    Invalid,
    Overflow,
}

enum Pending {
    Paren,
    Op(f64, Op),
}

const MAX_DIGITS: usize = 15;
const MAX_PENDING: usize = 64;

pub struct Calc {
    pub base: Base,
    pub angle: Angle,
    pub word: u32,
    pub inv: bool,
    pub hyp: bool,
    pub fe: bool,
    pub memory: f64,
    pub error: Option<Error>,
    /// Scientific view: operators have precedence. Standard view: strictly left to right.
    precedence: bool,
    value: f64,
    /// The number being typed.
    entry: Option<String>,
    pending: Vec<Pending>,
    /// Operator and right operand that a repeated "=" applies again.
    repeat: Option<(Op, f64)>,
    after_op: bool,
}

impl Calc {
    pub fn new() -> Self {
        Calc {
            base: Base::Dec,
            angle: Angle::Deg,
            word: 32,
            inv: false,
            hyp: false,
            fe: false,
            memory: 0.0,
            error: None,
            precedence: false,
            value: 0.0,
            entry: None,
            pending: Vec::new(),
            repeat: None,
            after_op: false,
        }
    }

    /// Switch between the standard and the scientific view. The displayed number is kept.
    pub fn set_scientific(&mut self, on: bool) {
        self.press(Key::Base(Base::Dec));
        self.precedence = on;
        self.pending.clear();
        self.repeat = None;
        self.after_op = false;
        (self.inv, self.hyp, self.fe) = (false, false, false);
    }

    /// Open parentheses.
    pub fn depth(&self) -> usize {
        self.pending
            .iter()
            .filter(|p| matches!(p, Pending::Paren))
            .count()
    }

    pub fn enabled(&self, key: Key) -> bool {
        let dec = self.base == Base::Dec;
        match key {
            Key::Digit(d) => u32::from(d) < self.base.radix(),
            Key::Fun(Fun::Int | Fun::Not | Fun::Square | Fun::Cube | Fun::Fact) => true,
            Key::Point | Key::Exp | Key::Fun(_) | Key::Pi | Key::Fe | Key::Hyp | Key::Angle(_) => {
                dec
            }
            Key::Word(_) => !dec,
            _ => true,
        }
    }

    pub fn press(&mut self, key: Key) {
        if !self.enabled(key) {
            return;
        }
        if self.error.is_some() {
            match key {
                Key::Digit(_) | Key::Point | Key::Clear | Key::ClearEntry | Key::Base(_) => {
                    self.clear()
                }
                _ => return,
            }
        }
        if let Err(e) = self.run(key) {
            self.clear();
            self.error = Some(e);
        }
    }

    fn run(&mut self, key: Key) -> Result<(), Error> {
        let was_op = std::mem::replace(&mut self.after_op, false);
        match key {
            Key::Digit(d) => self.digit(d),
            Key::Point => {
                let e = self.entry.get_or_insert_with(|| "0".into());
                if !e.contains(['.', 'e']) {
                    e.push('.');
                }
            }
            Key::Exp => {
                if let Some(e) = self.entry.as_mut().filter(|e| !e.contains('e')) {
                    e.push_str("e+");
                }
            }
            Key::Sign => self.sign()?,
            Key::Back => {
                if let Some(e) = &mut self.entry {
                    e.pop();
                    if e.ends_with("e+") || e.ends_with("e-") {
                        // Keep the empty exponent: the next digit continues it.
                    } else if e.ends_with('e') {
                        e.pop();
                    }
                    if e.is_empty() || e == "-" || e == "-0" {
                        *e = "0".into();
                    }
                } else {
                    self.after_op = was_op;
                }
            }
            Key::ClearEntry => {
                self.entry = None;
                self.value = 0.0;
            }
            Key::Clear => self.clear(),
            Key::Op(op) => {
                if was_op && matches!(self.pending.last(), Some(Pending::Op(..))) {
                    // A second operator replaces the first.
                    self.pending.pop();
                }
                self.commit();
                while let Some(&Pending::Op(a, o)) = self.pending.last() {
                    if self.precedence && level(o) < level(op) {
                        break;
                    }
                    self.pending.pop();
                    self.value = self.apply(a, o, self.value)?;
                }
                if self.pending.len() >= MAX_PENDING {
                    return Err(Error::Overflow);
                }
                self.pending.push(Pending::Op(self.value, op));
                self.after_op = true;
            }
            Key::Equals => self.equals()?,
            Key::Open => {
                if self.pending.len() >= MAX_PENDING {
                    return Err(Error::Overflow);
                }
                self.pending.push(Pending::Paren);
                self.entry = None;
                self.value = 0.0;
            }
            Key::Close => {
                if self.depth() > 0 {
                    self.commit();
                    while let Some(Pending::Op(a, o)) = self.pending.pop() {
                        self.value = self.apply(a, o, self.value)?;
                    }
                }
            }
            Key::Percent => {
                self.commit();
                let of = match self.pending.last() {
                    Some(&Pending::Op(a, Op::Add | Op::Sub)) => a,
                    _ => 1.0,
                };
                self.set(of * self.value / 100.0)?;
            }
            Key::Pi => {
                let turns = if std::mem::take(&mut self.inv) {
                    2.0
                } else {
                    1.0
                };
                self.set(turns * std::f64::consts::PI)?;
            }
            Key::Fun(f) => {
                self.commit();
                let (inv, hyp) = (std::mem::take(&mut self.inv), std::mem::take(&mut self.hyp));
                let v = self.function(f, self.value, inv, hyp)?;
                self.set(v)?;
            }
            Key::MemClear => self.memory = 0.0,
            Key::MemRecall => self.set(self.memory)?,
            Key::MemStore => {
                self.commit();
                self.memory = self.value;
                self.after_op = was_op;
            }
            Key::MemAdd => {
                self.commit();
                self.memory = finite(self.memory + self.value)?;
                self.after_op = was_op;
            }
            Key::Base(b) => {
                self.commit();
                self.base = b;
                (self.fe, self.hyp) = (false, false);
                self.set(self.value)?;
                self.after_op = was_op;
            }
            Key::Word(bits) => {
                self.commit();
                self.word = bits;
                self.set(self.value)?;
                self.after_op = was_op;
            }
            Key::Angle(a) => {
                self.angle = a;
                self.after_op = was_op;
            }
            Key::Inv => {
                self.inv = !self.inv;
                self.after_op = was_op;
            }
            Key::Hyp => {
                self.hyp = !self.hyp;
                self.after_op = was_op;
            }
            Key::Fe => {
                self.commit();
                self.fe = !self.fe;
                self.after_op = was_op;
            }
        }
        Ok(())
    }

    fn clear(&mut self) {
        self.error = None;
        self.entry = None;
        self.value = 0.0;
        self.pending.clear();
        self.repeat = None;
        (self.inv, self.hyp) = (false, false);
    }

    fn digit(&mut self, d: u8) {
        let Some(c) = char::from_digit(d.into(), 16) else {
            return;
        };
        let (base, word) = (self.base, self.word);
        let e = self.entry.get_or_insert_with(|| "0".into());
        let mut next = e.clone();
        if let Some(at) = e.find('e') {
            // At most three exponent digits.
            if e.len() - at > 4 {
                return;
            }
        } else if e == "0" || e == "-0" {
            next.pop();
        }
        next.push(c);
        let fits = if base == Base::Dec {
            next.contains('e') || next.chars().filter(char::is_ascii_digit).count() <= MAX_DIGITS
        } else {
            u64::from_str_radix(&next, base.radix()).is_ok_and(|v| v < 1 << word)
        };
        if fits {
            *e = next;
        }
    }

    fn sign(&mut self) -> Result<(), Error> {
        if self.base == Base::Dec {
            if let Some(e) = &mut self.entry {
                // While an exponent is typed, the key changes the sign of the exponent.
                let at = e.find('e').map_or(0, |i| i + 1);
                match e.as_bytes().get(at) {
                    Some(b'-') if at > 0 => e.replace_range(at..=at, "+"),
                    Some(b'+') => e.replace_range(at..=at, "-"),
                    Some(b'-') => drop(e.remove(0)),
                    _ => e.insert(0, '-'),
                }
                return Ok(());
            }
        }
        self.commit();
        self.set(-self.value)
    }

    /// End typing and take over the typed number.
    fn commit(&mut self) {
        if let Some(e) = self.entry.take() {
            self.value = if self.base == Base::Dec {
                // An exponent without digits counts as zero.
                e.trim_end_matches(['e', '+', '-']).parse().unwrap_or(0.0)
            } else {
                self.wrap(u64::from_str_radix(&e, self.base.radix()).unwrap_or(0) as f64)
            };
        }
    }

    fn set(&mut self, v: f64) -> Result<(), Error> {
        self.entry = None;
        let v = finite(v)?;
        self.value = if self.base == Base::Dec {
            v
        } else {
            self.wrap(v)
        };
        // No negative zero on the display.
        self.value += 0.0;
        Ok(())
    }

    fn bits(&self, v: f64) -> u64 {
        (v.trunc().rem_euclid((1u64 << 32) as f64) as u64) & ((1 << self.word) - 1)
    }

    /// The signed value of the lowest bits of `v`.
    fn wrap(&self, v: f64) -> f64 {
        let b = self.bits(v) as i64;
        (if b >> (self.word - 1) & 1 == 1 {
            b - (1 << self.word)
        } else {
            b
        }) as f64
    }

    fn equals(&mut self) -> Result<(), Error> {
        self.commit();
        let mut first = true;
        let mut worked = false;
        while let Some(p) = self.pending.pop() {
            if let Pending::Op(a, o) = p {
                if first {
                    self.repeat = Some((o, self.value));
                }
                (first, worked) = (false, true);
                self.value = self.apply(a, o, self.value)?;
            }
        }
        if !worked {
            if let Some((o, b)) = self.repeat {
                self.value = self.apply(self.value, o, b)?;
            }
        }
        Ok(())
    }

    fn apply(&mut self, a: f64, op: Op, b: f64) -> Result<f64, Error> {
        let inv = matches!(op, Op::Lsh | Op::Pow) && std::mem::take(&mut self.inv);
        let logic = |f: fn(u32, u32) -> u32| {
            let int = |v: f64| v.trunc().rem_euclid((1u64 << 32) as f64) as u32;
            f64::from(f(int(a), int(b)) as i32)
        };
        let v = match op {
            Op::Add => a + b,
            Op::Sub => a - b,
            Op::Mul => a * b,
            Op::Div | Op::Mod if b == 0.0 => return Err(Error::DivideByZero),
            Op::Div => a / b,
            Op::Mod => a % b,
            Op::And => logic(|a, b| a & b),
            Op::Or => logic(|a, b| a | b),
            Op::Xor => logic(|a, b| a ^ b),
            Op::Lsh => {
                let by = if inv { -b.trunc() } else { b.trunc() };
                (a.trunc() * by.exp2()).floor()
            }
            Op::Pow => {
                let p = if inv { 1.0 / b } else { b };
                // Odd roots of negative numbers are real.
                if inv && a < 0.0 && b % 2.0 != 0.0 && b.fract() == 0.0 {
                    -(-a).powf(p)
                } else {
                    a.powf(p)
                }
            }
        };
        if v.is_nan() {
            return Err(Error::Invalid);
        }
        let v = finite(v)?;
        Ok(if self.base == Base::Dec {
            v
        } else {
            self.wrap(v)
        })
    }

    fn function(&self, f: Fun, v: f64, inv: bool, hyp: bool) -> Result<f64, Error> {
        let unit = match self.angle {
            Angle::Deg => 180.0,
            Angle::Rad => std::f64::consts::PI,
            Angle::Grad => 200.0,
        };
        let rad = v / unit * std::f64::consts::PI;
        let angle = |r: f64| r / std::f64::consts::PI * unit;
        // sin(180 degrees) and friends are exactly zero.
        let snap = |v: f64| if v.abs() < 1e-15 { 0.0 } else { v };
        let r = match (f, inv, hyp) {
            (Fun::Sqrt, ..) | (Fun::Square, true, _) => v.sqrt(),
            (Fun::Recip, ..) if v == 0.0 => return Err(Error::DivideByZero),
            (Fun::Recip, ..) => 1.0 / v,
            (Fun::Sin, false, false) => snap(rad.sin()),
            (Fun::Cos, false, false) => snap(rad.cos()),
            (Fun::Tan, false, false) if snap(rad.cos()) == 0.0 => return Err(Error::Invalid),
            (Fun::Tan, false, false) => snap(rad.tan()),
            (Fun::Sin, true, false) => angle(v.asin()),
            (Fun::Cos, true, false) => angle(v.acos()),
            (Fun::Tan, true, false) => angle(v.atan()),
            (Fun::Sin, false, true) => v.sinh(),
            (Fun::Cos, false, true) => v.cosh(),
            (Fun::Tan, false, true) => v.tanh(),
            (Fun::Sin, true, true) => v.asinh(),
            (Fun::Cos, true, true) => v.acosh(),
            (Fun::Tan, true, true) => v.atanh(),
            (Fun::Ln | Fun::Log, false, _) if v <= 0.0 => return Err(Error::Invalid),
            (Fun::Ln, false, _) => v.ln(),
            (Fun::Ln, true, _) => v.exp(),
            (Fun::Log, false, _) => v.log10(),
            (Fun::Log, true, _) => 10f64.powf(v),
            (Fun::Square, false, _) => v * v,
            (Fun::Cube, false, _) => v * v * v,
            (Fun::Cube, true, _) => v.cbrt(),
            (Fun::Fact, ..) if v < 0.0 || v.fract() != 0.0 => return Err(Error::Invalid),
            (Fun::Fact, ..) if v > 170.0 => return Err(Error::Overflow),
            (Fun::Fact, ..) => (1..=v as u32).map(f64::from).product(),
            (Fun::Dms, false, _) => dms(v),
            (Fun::Dms, true, _) => degrees(v),
            (Fun::Int, false, _) => v.trunc(),
            (Fun::Int, true, _) => v.fract(),
            (Fun::Not, ..) => -v.trunc() - 1.0,
        };
        if r.is_nan() {
            Err(Error::Invalid)
        } else {
            finite(r)
        }
    }

    /// Replace the current number with pasted text. Returns false when it is not a number.
    pub fn paste(&mut self, text: &str) -> bool {
        let text = text.trim();
        let v = if self.base == Base::Dec {
            text.parse::<f64>().ok().filter(|v| v.is_finite())
        } else {
            u32::from_str_radix(text, self.base.radix())
                .ok()
                .map(f64::from)
        };
        let Some(v) = v else { return false };
        if self.error.is_some() {
            self.clear();
        }
        self.after_op = false;
        self.set(v).is_ok()
    }

    /// The displayed number as plain text for the clipboard.
    pub fn copy(&self) -> String {
        self.display().trim_end_matches('.').replace(".e", "e")
    }

    /// The number on the display.
    pub fn display(&self) -> String {
        if let Some(e) = &self.entry {
            let mut s = e.to_uppercase();
            if self.base == Base::Dec {
                s = s.replace('E', "e");
                if !s.contains(['.', 'e']) {
                    s.push('.');
                }
            }
            return s;
        }
        match self.base {
            Base::Dec => format_decimal(self.value, self.fe),
            Base::Hex => format!("{:X}", self.bits(self.value)),
            Base::Oct => format!("{:o}", self.bits(self.value)),
            Base::Bin => format!("{:b}", self.bits(self.value)),
        }
    }
}

fn level(op: Op) -> u8 {
    match op {
        Op::Or | Op::Xor => 0,
        Op::And => 1,
        Op::Add | Op::Sub => 2,
        Op::Lsh => 3,
        Op::Mul | Op::Div | Op::Mod => 4,
        Op::Pow => 5,
    }
}

fn finite(v: f64) -> Result<f64, Error> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(Error::Overflow)
    }
}

/// Decimal degrees to degrees.minutesseconds.
fn dms(v: f64) -> f64 {
    // Work in whole units of 1e-6 seconds so that 60 seconds never appear.
    let units = (v.abs() * 3600.0 * 1e6).round();
    let (deg, rest) = ((units / 3600e6).trunc(), units % 3600e6);
    let (min, sec) = ((rest / 60e6).trunc(), rest % 60e6 / 1e6);
    v.signum() * (deg + min / 100.0 + sec / 10000.0)
}

/// degrees.minutesseconds to decimal degrees.
fn degrees(v: f64) -> f64 {
    let units = (v.abs() * 1e10).round();
    let (deg, rest) = ((units / 1e10).trunc(), units % 1e10);
    let (min, sec) = ((rest / 1e8).trunc(), rest % 1e8 / 1e6);
    v.signum() * (deg + min / 60.0 + sec / 3600.0)
}

/// Up to 15 significant digits, always with a decimal point like the original.
fn format_decimal(v: f64, scientific: bool) -> String {
    let e = format!("{v:.14e}");
    let (mantissa, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let trim = |s: &str| {
        let s = if s.contains('.') {
            s.trim_end_matches('0')
        } else {
            s
        };
        if s.contains('.') {
            s.to_string()
        } else {
            format!("{s}.")
        }
    };
    if scientific || !(-7..15).contains(&exp) {
        format!(
            "{}e{}{:03}",
            trim(mantissa),
            if exp < 0 { '-' } else { '+' },
            exp.abs()
        )
    } else {
        trim(&format!("{v:.*}", (14 - exp) as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Type keys: digits and operators as characters, functions by name between spaces.
    fn keys(c: &mut Calc, text: &str) -> String {
        for word in text.split(' ') {
            let key = match word {
                "sqrt" => Key::Fun(Fun::Sqrt),
                "recip" => Key::Fun(Fun::Recip),
                "sin" => Key::Fun(Fun::Sin),
                "tan" => Key::Fun(Fun::Tan),
                "ln" => Key::Fun(Fun::Ln),
                "sq" => Key::Fun(Fun::Square),
                "fact" => Key::Fun(Fun::Fact),
                "dms" => Key::Fun(Fun::Dms),
                "not" => Key::Fun(Fun::Not),
                "inv" => Key::Inv,
                "exp" => Key::Exp,
                "neg" => Key::Sign,
                "back" => Key::Back,
                "ce" => Key::ClearEntry,
                "ms" => Key::MemStore,
                "mr" => Key::MemRecall,
                "m+" => Key::MemAdd,
                "mod" => Key::Op(Op::Mod),
                "and" => Key::Op(Op::And),
                "lsh" => Key::Op(Op::Lsh),
                "hex" => Key::Base(Base::Hex),
                "dec" => Key::Base(Base::Dec),
                "bin" => Key::Base(Base::Bin),
                "byte" => Key::Word(8),
                "C" => Key::Clear,
                _ => {
                    for ch in word.chars() {
                        c.press(match ch {
                            '+' => Key::Op(Op::Add),
                            '-' => Key::Op(Op::Sub),
                            '*' => Key::Op(Op::Mul),
                            '/' => Key::Op(Op::Div),
                            '^' => Key::Op(Op::Pow),
                            '=' => Key::Equals,
                            '%' => Key::Percent,
                            '(' => Key::Open,
                            ')' => Key::Close,
                            '.' => Key::Point,
                            d => Key::Digit(d.to_digit(16).unwrap() as u8),
                        });
                    }
                    continue;
                }
            };
            c.press(key);
        }
        c.display()
    }

    fn standard(text: &str) -> String {
        keys(&mut Calc::new(), text)
    }

    fn scientific(text: &str) -> String {
        let mut c = Calc::new();
        c.set_scientific(true);
        keys(&mut c, text)
    }

    #[test]
    fn standard_view_works_left_to_right() {
        assert_eq!(standard("1+2*3="), "9.");
        assert_eq!(standard("7*8="), "56.");
        assert_eq!(standard("0.1+0.2="), "0.3");
        assert_eq!(standard("10/4="), "2.5");
        assert_eq!(standard("5+*3="), "15.");
    }

    #[test]
    fn scientific_view_has_precedence_and_parentheses() {
        assert_eq!(scientific("1+2*3="), "7.");
        assert_eq!(scientific("(1+2)*3="), "9.");
        assert_eq!(scientific("2*(3+4*(1+1))="), "22.");
        assert_eq!(scientific("2*3^2="), "18.");
        assert_eq!(scientific("2*(3+4="), "14.");
        assert_eq!(scientific("17 mod 5="), "2.");
        assert_eq!(scientific("27^3 inv ="), "3.");
    }

    #[test]
    fn equals_repeats_the_last_operation() {
        assert_eq!(standard("2+3=="), "8.");
        assert_eq!(standard("5+="), "10.");
        assert_eq!(standard("2+3=7="), "10.");
        assert_eq!(standard("7="), "7.");
    }

    #[test]
    fn typing_and_correcting() {
        assert_eq!(standard("0"), "0.");
        assert_eq!(standard("007"), "7.");
        assert_eq!(standard("1.5.2"), "1.52");
        assert_eq!(standard("12 back"), "1.");
        assert_eq!(standard("1 neg back"), "0.");
        assert_eq!(standard("5 neg +2="), "-3.");
        assert_eq!(standard("5+9 ce 2="), "7.");
        assert_eq!(standard("1234567890123456"), "123456789012345.");
        assert_eq!(standard("2+3=4"), "4.");
        assert_eq!(standard("4 sqrt 9"), "9.");
    }

    #[test]
    fn exponents() {
        assert_eq!(scientific("1.5 exp 3="), "1500.");
        assert_eq!(scientific("15 exp neg 1="), "1.5");
        assert_eq!(scientific("2 exp ="), "2.");
        assert_eq!(scientific("2 exp 5 back back back 3"), "3.");
        assert_eq!(
            standard("999999999999999*999999999999999="),
            "9.99999999999998e+029"
        );
        assert_eq!(standard("1/3="), "0.333333333333333");
    }

    #[test]
    fn percent_and_memory() {
        assert_eq!(standard("200+10%="), "220.");
        assert_eq!(standard("200*10%="), "20.");
        assert_eq!(standard("5 ms C 2+ mr ="), "7.");
        assert_eq!(standard("5 ms m+ C mr"), "10.");
    }

    #[test]
    fn functions() {
        assert_eq!(standard("9 sqrt"), "3.");
        assert_eq!(standard("4 recip"), "0.25");
        assert_eq!(scientific("30 sin"), "0.5");
        assert_eq!(scientific("180 sin"), "0.");
        assert_eq!(scientific("0.5 inv sin"), "30.");
        assert_eq!(scientific("45 tan"), "1.");
        assert_eq!(scientific("5 fact"), "120.");
        assert_eq!(scientific("16 inv sq"), "4.");
        assert_eq!(scientific("1.5 dms"), "1.3");
        assert_eq!(scientific("1.3 inv dms"), "1.5");
    }

    #[test]
    fn errors_are_kept_until_new_input() {
        let mut c = Calc::new();
        c.set_scientific(true);
        for (text, error) in [
            ("1/0=", Error::DivideByZero),
            ("0 recip", Error::DivideByZero),
            ("1 neg sqrt", Error::Invalid),
            ("90 tan", Error::Invalid),
            ("0 ln", Error::Invalid),
            ("1.5 fact", Error::Invalid),
            ("171 fact", Error::Overflow),
            ("9 exp 300*9 exp 300=", Error::Overflow),
        ] {
            keys(&mut c, "C");
            keys(&mut c, text);
            assert_eq!(c.error, Some(error), "{text}");
            c.press(Key::Op(Op::Add));
            assert_eq!(c.error, Some(error), "{text}");
        }
        assert_eq!(keys(&mut c, "5"), "5.");
        assert_eq!(c.error, None);
    }

    #[test]
    fn number_bases_and_words() {
        assert_eq!(scientific("255 hex"), "FF");
        assert_eq!(scientific("hex ff+1="), "100");
        assert_eq!(scientific("hex ff dec"), "255.");
        assert_eq!(scientific("5 bin"), "101");
        assert_eq!(scientific("bin 129"), "1");
        assert_eq!(scientific("1 neg hex"), "FFFFFFFF");
        assert_eq!(scientific("1 neg hex byte"), "FF");
        assert_eq!(scientific("hex byte 1ff"), "1F");
        assert_eq!(scientific("0 hex not dec"), "-1.");
        assert_eq!(scientific("12 and 10="), "8.");
        assert_eq!(scientific("1 lsh 4="), "16.");
        assert_eq!(scientific("16 lsh 4 inv ="), "1.");
        assert_eq!(scientific("hex 7fffffff+1= dec"), "-2147483648.");
    }

    #[test]
    fn copy_and_paste() {
        let mut c = Calc::new();
        assert!(c.paste(" -12.50\n"));
        assert_eq!(
            (c.display().as_str(), c.copy().as_str()),
            ("-12.5", "-12.5")
        );
        assert!(!c.paste("abc") && !c.paste("nan") && !c.paste(""));
        assert_eq!(c.copy(), "-12.5");
        keys(&mut c, "C 2+");
        assert!(c.paste("1e20"));
        assert_eq!(c.copy(), "1e+020");
        keys(&mut c, "C 5 hex");
        assert!(c.paste("ff"));
        assert_eq!(c.copy(), "FF");
    }

    #[test]
    fn changing_the_view_keeps_the_number() {
        let mut c = Calc::new();
        c.set_scientific(true);
        keys(&mut c, "2+ff hex 1f");
        c.set_scientific(false);
        assert_eq!(c.display(), "31.");
        assert_eq!(keys(&mut c, "="), "31.");
    }
}
