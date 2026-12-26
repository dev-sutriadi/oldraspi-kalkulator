//! Number marks from the Ruztpi regional settings, `~/.config/ruztpi/region.conf`, written by
//! the Control Panel. Without the file numbers are shown as before: a point and no grouping.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Marks {
    pub decimal: char,
    pub group: Option<char>,
}

impl Default for Marks {
    fn default() -> Self {
        Marks {
            decimal: '.',
            group: None,
        }
    }
}

impl Marks {
    pub fn load() -> Self {
        let dir = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".config")));
        let text = dir.and_then(|d| std::fs::read_to_string(d.join("ruztpi/region.conf")).ok());
        Self::parse(&text.unwrap_or_default())
    }

    fn parse(text: &str) -> Self {
        let mut marks = Marks::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let mark = match value.trim() {
                "comma" => Some(','),
                "dot" => Some('.'),
                "space" => Some(' '),
                _ => None,
            };
            match (key.trim(), mark) {
                ("decimal", Some(m)) => marks.decimal = m,
                ("group", m) => marks.group = m,
                _ => {}
            }
        }
        marks
    }

    /// A decimal number as the region writes it. Numbers with an exponent are not grouped.
    pub fn show(&self, number: &str) -> String {
        let (sign, rest) = match number.strip_prefix('-') {
            Some(rest) => ("-", rest),
            None => ("", number),
        };
        let end = rest.find(['.', 'e']).unwrap_or(rest.len());
        let (whole, tail) = rest.split_at(end);
        let mut out = sign.to_string();
        let group = self.group.filter(|_| !rest.contains('e'));
        for (i, c) in whole.chars().enumerate() {
            if let Some(g) = group.filter(|_| i > 0 && (whole.len() - i) % 3 == 0) {
                out.push(g);
            }
            out.push(c);
        }
        out.push_str(&tail.replace('.', &self.decimal.to_string()));
        out
    }

    /// The number for the clipboard: the region's decimal mark, no grouping.
    pub fn copied(&self, number: &str) -> String {
        number.replace('.', &self.decimal.to_string())
    }

    /// Pasted text with a point as decimal mark. Text without the region's decimal mark is
    /// left as it is, so that "1.5" from elsewhere never becomes 15.
    pub fn pasted(&self, text: &str) -> String {
        let text = text.trim();
        if self.decimal == ',' && text.contains(',') {
            return text.replace(['.', ' '], "").replace(',', ".");
        }
        match self.group {
            Some(',') if self.decimal == '.' => text.replace(',', ""),
            Some('.') if text.matches('.').count() > 1 => text.replace('.', ""),
            Some(' ') => text.replace(' ', ""),
            _ => text.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indonesian_marks() {
        let m = Marks::parse("region = id-ID\ndecimal = comma\ngroup = dot\n");
        assert_eq!(m.show("-1234567.5"), "-1.234.567,5");
        assert_eq!(m.show("100."), "100,");
        assert_eq!(m.show("1.5e+020"), "1,5e+020");
        assert_eq!(m.copied("1234.5"), "1234,5");
        assert_eq!(m.pasted("1.234,5"), "1234.5");
        assert_eq!(m.pasted("1.5"), "1.5");
        assert_eq!(m.pasted("1.234.567"), "1234567");
    }

    #[test]
    fn without_a_file_nothing_changes() {
        let m = Marks::parse("");
        assert_eq!(m.show("1234567.5"), "1234567.5");
        assert_eq!(m.pasted("1.5"), "1.5");
    }
}
