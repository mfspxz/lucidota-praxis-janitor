//! Minimal JSON: a parser and a canonical serializer.
//!
//! Canonical form (the digest substrate for the whole gate): object keys
//! sorted lexicographically, no insignificant whitespace, strings escaped
//! minimally (quote, backslash, control characters as \u00XX), numbers
//! carried as their raw token so integers never acquire float noise.
//! Two parties computing the digest of the same logical object get the
//! same bytes — that is the entire point.

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// Raw number token, exactly as written / constructed.
    Num(String),
    Str(String),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
}

impl Value {
    pub fn obj(pairs: Vec<(String, Value)>) -> Value {
        Value::Obj(pairs)
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Num(raw) => raw.parse::<i64>().ok(),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Value::Num(raw) => raw.parse::<u64>().ok(),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn string(s: &str) -> Value {
        Value::Str(s.to_string())
    }

    pub fn i64(n: i64) -> Value {
        Value::Num(n.to_string())
    }

    pub fn u64(n: u64) -> Value {
        Value::Num(n.to_string())
    }

    /// Canonical serialization: sorted keys, no whitespace.
    pub fn to_canonical(&self) -> String {
        let mut out = String::new();
        self.write_canonical(&mut out);
        out
    }

    fn write_canonical(&self, out: &mut String) {
        match self {
            Value::Null => out.push_str("null"),
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Num(raw) => out.push_str(raw),
            Value::Str(s) => write_json_string(s, out),
            Value::Arr(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write_canonical(out);
                }
                out.push(']');
            }
            Value::Obj(pairs) => {
                let mut sorted: Vec<&(String, Value)> = pairs.iter().collect();
                sorted.sort_by(|a, b| a.0.cmp(&b.0));
                out.push('{');
                for (i, (k, v)) in sorted.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_json_string(k, out);
                    out.push(':');
                    v.write_canonical(out);
                }
                out.push('}');
            }
        }
    }
}

fn write_json_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

// ---------------------------------------------------------------- parser

pub fn parse(input: &str) -> Result<Value, String> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let value = parse_value(bytes, &mut pos)?;
    skip_ws(bytes, &mut pos);
    if pos != bytes.len() {
        return Err(format!("trailing data at byte {}", pos));
    }
    Ok(value)
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && matches!(bytes[*pos], b' ' | b'\t' | b'\n' | b'\r') {
        *pos += 1;
    }
}

fn parse_value(bytes: &[u8], pos: &mut usize) -> Result<Value, String> {
    skip_ws(bytes, pos);
    if *pos >= bytes.len() {
        return Err("unexpected end of input".to_string());
    }
    match bytes[*pos] {
        b'{' => parse_object(bytes, pos),
        b'[' => parse_array(bytes, pos),
        b'"' => Ok(Value::Str(parse_string(bytes, pos)?)),
        b't' => parse_lit(bytes, pos, "true", Value::Bool(true)),
        b'f' => parse_lit(bytes, pos, "false", Value::Bool(false)),
        b'n' => parse_lit(bytes, pos, "null", Value::Null),
        b'-' | b'0'..=b'9' => parse_number(bytes, pos),
        c => Err(format!("unexpected character '{}' at byte {}", c as char, pos)),
    }
}

fn parse_lit(bytes: &[u8], pos: &mut usize, lit: &str, value: Value) -> Result<Value, String> {
    if bytes.len() - *pos >= lit.len() && &bytes[*pos..*pos + lit.len()] == lit.as_bytes() {
        *pos += lit.len();
        Ok(value)
    } else {
        Err(format!("invalid literal at byte {}", pos))
    }
}

fn parse_number(bytes: &[u8], pos: &mut usize) -> Result<Value, String> {
    let start = *pos;
    if *pos < bytes.len() && bytes[*pos] == b'-' {
        *pos += 1;
    }
    while *pos < bytes.len()
        && matches!(bytes[*pos], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
    {
        *pos += 1;
    }
    if *pos == start {
        return Err(format!("invalid number at byte {}", start));
    }
    let raw = std::str::from_utf8(&bytes[start..*pos])
        .map_err(|_| "invalid utf-8 in number".to_string())?;
    // Any valid JSON number token is carried verbatim; integer reads
    // (as_i64/as_u64) fail on non-integer tokens at the point of use.
    // Canonical serialization reproduces the raw token, so signer and
    // verifier always agree on the bytes.
    if !raw.contains('.') && !raw.contains('e') && !raw.contains('E') {
        raw.parse::<i64>()
            .map_err(|_| format!("number out of range: {}", raw))?;
    }
    Ok(Value::Num(raw.to_string()))
}

fn parse_string(bytes: &[u8], pos: &mut usize) -> Result<String, String> {
    // bytes[*pos] == '"'
    *pos += 1;
    let mut out = String::new();
    loop {
        if *pos >= bytes.len() {
            return Err("unterminated string".to_string());
        }
        let c = bytes[*pos];
        match c {
            b'"' => {
                *pos += 1;
                return Ok(out);
            }
            b'\\' => {
                *pos += 1;
                if *pos >= bytes.len() {
                    return Err("unterminated escape".to_string());
                }
                let e = bytes[*pos];
                *pos += 1;
                match e {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let hi = parse_hex4(bytes, pos)?;
                        if (0xD800..0xDC00).contains(&hi) {
                            // High surrogate: expect \uXXXX low surrogate.
                            if *pos + 1 < bytes.len()
                                && bytes[*pos] == b'\\'
                                && bytes[*pos + 1] == b'u'
                            {
                                *pos += 2;
                                let lo = parse_hex4(bytes, pos)?;
                                if !(0xDC00..0xE000).contains(&lo) {
                                    return Err("invalid low surrogate".to_string());
                                }
                                let cp =
                                    0x10000 + (((hi - 0xD800) as u32) << 10) + (lo - 0xDC00) as u32;
                                out.push(
                                    char::from_u32(cp)
                                        .ok_or_else(|| "invalid code point".to_string())?,
                                );
                            } else {
                                return Err("lone high surrogate".to_string());
                            }
                        } else if (0xDC00..0xE000).contains(&hi) {
                            return Err("lone low surrogate".to_string());
                        } else {
                            out.push(
                                char::from_u32(hi as u32)
                                    .ok_or_else(|| "invalid code point".to_string())?,
                            );
                        }
                    }
                    _ => return Err(format!("invalid escape '\\{}'", e as char)),
                }
            }
            _ => {
                // Consume one UTF-8 encoded character, decoding from at
                // most 4 bytes. (Validating the whole remaining input
                // per character here was O(n^2) per string — it made a
                // 17k-line JSONL scan take minutes.)
                let len = if c < 0x80 {
                    1
                } else if c >> 5 == 0b110 {
                    2
                } else if c >> 4 == 0b1110 {
                    3
                } else if c >> 3 == 0b11110 {
                    4
                } else {
                    return Err("invalid utf-8 in string".to_string());
                };
                if *pos + len > bytes.len() {
                    return Err("truncated utf-8 in string".to_string());
                }
                let s = std::str::from_utf8(&bytes[*pos..*pos + len])
                    .map_err(|_| "invalid utf-8 in string".to_string())?;
                let ch = s.chars().next().ok_or("empty char")?;
                out.push(ch);
                *pos += len;
            }
        }
    }
}

fn parse_hex4(bytes: &[u8], pos: &mut usize) -> Result<u16, String> {
    if *pos + 4 > bytes.len() {
        return Err("truncated \\u escape".to_string());
    }
    let mut v: u16 = 0;
    for i in 0..4 {
        let c = bytes[*pos + i];
        let d = match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            b'A'..=b'F' => c - b'A' + 10,
            _ => return Err("invalid hex in \\u escape".to_string()),
        };
        v = (v << 4) | d as u16;
    }
    *pos += 4;
    Ok(v)
}

fn parse_array(bytes: &[u8], pos: &mut usize) -> Result<Value, String> {
    *pos += 1; // [
    let mut items = Vec::new();
    skip_ws(bytes, pos);
    if *pos < bytes.len() && bytes[*pos] == b']' {
        *pos += 1;
        return Ok(Value::Arr(items));
    }
    loop {
        items.push(parse_value(bytes, pos)?);
        skip_ws(bytes, pos);
        if *pos >= bytes.len() {
            return Err("unterminated array".to_string());
        }
        match bytes[*pos] {
            b',' => *pos += 1,
            b']' => {
                *pos += 1;
                return Ok(Value::Arr(items));
            }
            c => return Err(format!("expected ',' or ']' got '{}'", c as char)),
        }
    }
}

fn parse_object(bytes: &[u8], pos: &mut usize) -> Result<Value, String> {
    *pos += 1; // {
    let mut pairs = Vec::new();
    skip_ws(bytes, pos);
    if *pos < bytes.len() && bytes[*pos] == b'}' {
        *pos += 1;
        return Ok(Value::Obj(pairs));
    }
    loop {
        skip_ws(bytes, pos);
        if *pos >= bytes.len() || bytes[*pos] != b'"' {
            return Err(format!("expected object key at byte {}", pos));
        }
        let key = parse_string(bytes, pos)?;
        skip_ws(bytes, pos);
        if *pos >= bytes.len() || bytes[*pos] != b':' {
            return Err(format!("expected ':' at byte {}", pos));
        }
        *pos += 1;
        let value = parse_value(bytes, pos)?;
        pairs.push((key, value));
        skip_ws(bytes, pos);
        if *pos >= bytes.len() {
            return Err("unterminated object".to_string());
        }
        match bytes[*pos] {
            b',' => *pos += 1,
            b'}' => {
                *pos += 1;
                return Ok(Value::Obj(pairs));
            }
            c => return Err(format!("expected ',' or '}}' got '{}'", c as char)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_sorts_keys_and_strips_space() {
        let v = parse(r#"{ "b": 1,  "a" : [ true, null, "x" ] }"#).unwrap();
        assert_eq!(v.to_canonical(), r#"{"a":[true,null,"x"],"b":1}"#);
    }

    #[test]
    fn roundtrip_nested() {
        let src = r#"{"checks":{"1":"pass","2":"fail"},"n":-42,"s":"a\"b\\c\nd"}"#;
        let v = parse(src).unwrap();
        assert_eq!(v.to_canonical(), src);
        assert_eq!(v.get("n").unwrap().as_i64(), Some(-42));
    }

    #[test]
    fn floats_parse_but_do_not_read_as_integers() {
        let v = parse("1.5").unwrap();
        assert_eq!(v.as_i64(), None);
        assert_eq!(v.to_canonical(), "1.5");
        assert!(parse("{} garbage").is_err());
        assert!(parse("").is_err());
    }

    #[test]
    fn unicode_escapes() {
        let v = parse(r#""Aé""#).unwrap();
        assert_eq!(v.as_str(), Some("Aé"));
    }
}
