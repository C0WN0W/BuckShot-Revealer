pub fn str_field(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let start = json.find(&pat)? + pat.len();
    let rest = &json[start..];
    let colon = rest.find(':')?;
    let rest = rest[colon + 1..].trim_start();
    if let Some(inner) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some('u') => {
                        // 只跳过 \uXXXX，本项目 payload 用不到
                        for _ in 0..4 {
                            chars.next();
                        }
                    }
                    Some(other) => out.push(other),
                    None => return None,
                },
                '"' => return Some(out),
                other => out.push(other),
            }
        }
        None
    } else {
        let end = rest
            .find(|c: char| c == ',' || c == '}' || c.is_whitespace())
            .unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

pub fn int_field(json: &str, key: &str) -> Option<i64> {
    str_field(json, key)?.trim().parse::<i64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHELLS: &str = r#"{"type":"shells","seq":"1011","array":["live","blank","live","live"],"count":4,"live":3,"blank":1,"ts":1733820000123}"#;

    #[test]
    fn reads_seq_and_numbers() {
        assert_eq!(str_field(SHELLS, "type").unwrap(), "shells");
        assert_eq!(str_field(SHELLS, "seq").unwrap(), "1011");
        assert_eq!(int_field(SHELLS, "ts").unwrap(), 1733820000123);
    }

    #[test]
    fn missing_field_is_none() {
        assert!(str_field(SHELLS, "nope").is_none());
    }
}
