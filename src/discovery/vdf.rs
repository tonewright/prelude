// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;

use crate::malformed;

const MAX_FIELDS: usize = 65_536;
const MAX_DEPTH: u8 = 32;

pub(super) enum Value {
    Text(String),
    Object(Entries),
}

pub(super) type Entries = Vec<(String, Value)>;

pub(super) fn get<'a>(entries: &'a Entries, key: &str) -> io::Result<&'a str> {
    let mut matches = entries.iter().filter(|(k, _)| k.eq_ignore_ascii_case(key));
    match (matches.next(), matches.next()) {
        (Some((_, Value::Text(value))), None) => Ok(value),
        _ => Err(malformed("missing or ambiguous manifest field")),
    }
}

pub(super) fn parse(text: &str, root: &str) -> io::Result<Entries> {
    let mut input = Parser { tail: text.trim_start_matches('\u{feff}'), left: MAX_FIELDS };
    if !input.quoted()?.eq_ignore_ascii_case(root) {
        return Err(malformed("unexpected manifest root"));
    }
    let entries = input.object(0)?;
    if !input.skip().is_empty() {
        return Err(malformed("trailing manifest data"));
    }
    Ok(entries)
}

struct Parser<'a> {
    tail: &'a str,
    left: usize,
}

impl Parser<'_> {
    fn skip(&mut self) -> &str {
        loop {
            self.tail = self.tail.trim_start();
            if !self.tail.starts_with("//") {
                return self.tail;
            }
            self.tail = self.tail.split_once('\n').map_or("", |(_, rest)| rest);
        }
    }

    fn quoted(&mut self) -> io::Result<String> {
        if !self.skip().starts_with('"') {
            return Err(malformed("expected a quoted string"));
        }
        let mut chars = self.tail[1..].chars();
        let mut out = String::new();
        while let Some(c) = chars.next() {
            match c {
                '"' => {
                    self.tail = chars.as_str();
                    return Ok(out);
                }
                '\\' => match chars.next() {
                    Some(c @ ('\\' | '"')) => out.push(c),
                    Some(c) => {
                        out.push('\\');
                        out.push(c);
                    }
                    None => break,
                },
                _ => out.push(c),
            }
        }
        Err(malformed("unterminated manifest string"))
    }

    fn object(&mut self, depth: u8) -> io::Result<Entries> {
        if depth > MAX_DEPTH || !self.skip().starts_with('{') {
            return Err(malformed("invalid manifest object or depth"));
        }
        self.tail = &self.tail[1..];
        let mut entries = Vec::new();
        while !self.skip().starts_with('}') {
            self.left = self.left.checked_sub(1).ok_or_else(|| malformed("too many manifest fields"))?;
            let key = self.quoted()?;
            let value = if self.skip().starts_with('{') {
                Value::Object(self.object(depth + 1)?)
            } else {
                Value::Text(self.quoted()?)
            };
            entries.push((key, value));
        }
        self.tail = &self.tail[1..];
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_unique_direct_field_counts() {
        let data = parse(r#""R" { "child" { "path" "hidden" } "Path" "D:\\A\"B" }"#, "r").unwrap();
        assert_eq!(get(&data, "path").unwrap(), r#"D:\A"B"#);
        let dup = parse(r#""r" { "a" "1" "A" "2" }"#, "r").unwrap();
        assert!(get(&dup, "a").is_err());
    }

    #[test]
    fn malformed_or_deep_input_is_refused() {
        for bad in [r#""r" { "a" "1"#, r#""r" {} {}"#, r#""r" { "#] {
            assert!(parse(bad, "r").is_err());
        }
        let nested = |depth: usize| {
            format!("\"r\" {{ {} {}", "\"k\" {".repeat(depth), "}".repeat(depth + 1))
        };
        let limit = usize::from(MAX_DEPTH);
        assert!(parse(&nested(limit), "r").is_ok());
        assert!(parse(&nested(limit + 1), "r").is_err());
    }
}
