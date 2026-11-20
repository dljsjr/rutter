use std::borrow::Cow;
use std::fmt::Write;

use serde::Deserialize;
use serde_json::value::RawValue;

#[derive(Deserialize)]
pub(super) struct Text<'a>(#[serde(borrow)] pub(super) Cow<'a, str>);

pub(super) fn string(raw: &RawValue) -> Option<Cow<'_, str>> {
    if !raw.get().starts_with('"') {
        return None;
    }
    serde_json::from_str::<Text<'_>>(raw.get())
        .ok()
        .map(|text| text.0)
}

pub(super) fn varchar(raw: &RawValue) -> Option<Cow<'_, str>> {
    if raw.get().starts_with('"') {
        string(raw)
    } else {
        let mut text = String::new();
        append_json(&mut text, raw)?;
        Some(Cow::Owned(text))
    }
}

pub(super) fn tool_call_text<'a>(
    name: &'a str,
    arguments: Option<&RawValue>,
) -> Option<Cow<'a, str>> {
    let Some(arguments) = arguments else {
        return Some(Cow::Borrowed(name));
    };
    let mut text = name.to_owned();
    text.push(' ');
    append_json(&mut text, arguments)?;
    Some(Cow::Owned(text))
}

// Keeps the text form of earlier rutter versions: escapes decoded so they can be
// searched, source key order and duplicate keys kept.
// Scan the validated raw JSON without building a value tree.
pub(super) fn append_json(output: &mut String, raw: &RawValue) -> Option<()> {
    let mut rest = raw.get();
    while let Some(&first) = rest.as_bytes().first() {
        match first {
            b' ' | b'\t' | b'\r' | b'\n' => rest = &rest[1..],
            b'"' => {
                let (quoted, needs_decoding) = quoted_string(rest)?;
                if needs_decoding {
                    let Text(text) = serde_json::from_str::<Text<'_>>(quoted).ok()?;
                    write_json_string(output, &text);
                } else {
                    output.push_str(quoted);
                }
                rest = &rest[quoted.len()..];
            }
            b'-' | b'0'..=b'9' | b't' | b'f' | b'n' => {
                let end = rest
                    .find([' ', '\t', '\r', '\n', ',', ']', '}'])
                    .unwrap_or(rest.len());
                let token = &rest[..end];
                if matches!(first, b'-' | b'0'..=b'9') {
                    write_json_number(output, token);
                } else {
                    output.push_str(token);
                }
                rest = &rest[end..];
            }
            b'{' | b'}' | b'[' | b']' | b':' | b',' => {
                output.push(char::from(first));
                rest = &rest[1..];
            }
            _ => return None,
        }
    }
    Some(())
}

fn quoted_string(json: &str) -> Option<(&str, bool)> {
    let mut escaped = false;
    let mut needs_decoding = false;
    for (index, &byte) in json.as_bytes().iter().enumerate().skip(1) {
        if escaped {
            needs_decoding |= matches!(byte, b'u' | b'/');
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            return Some((&json[..=index], needs_decoding));
        }
    }
    None
}

fn write_json_string(output: &mut String, text: &str) {
    output.push('"');
    for character in text.chars() {
        match character {
            '"' => output.push_str(r#"\""#),
            '\\' => output.push_str(r"\\"),
            '\u{8}' => output.push_str(r"\b"),
            '\u{c}' => output.push_str(r"\f"),
            '\n' => output.push_str(r"\n"),
            '\r' => output.push_str(r"\r"),
            '\t' => output.push_str(r"\t"),
            '\0'..='\u{1f}' => {
                let _ = write!(output, "\\u{:04X}", u32::from(character));
            }
            _ => output.push(character),
        }
    }
    output.push('"');
}

fn write_json_number(output: &mut String, token: &str) {
    if token == "-0" {
        output.push('0');
    } else if token.contains(['.', 'e', 'E'])
        && let Ok(number) = token.parse::<f64>()
        && number.is_finite()
    {
        // JSON's shortest decimal rounds ties to even; Rust's Display does not.
        if let Ok(shortest) = serde_json::to_string(&number) {
            write_json_decimal(output, &shortest);
        }
    } else {
        output.push_str(token);
    }
}

fn write_json_decimal(output: &mut String, shortest: &str) {
    let Some((mantissa, exponent)) = shortest.split_once('e') else {
        output.push_str(shortest);
        return;
    };
    let Ok(exponent) = exponent.parse::<i32>() else {
        output.push_str(shortest);
        return;
    };
    if !(-6..21).contains(&exponent) {
        let _ = write!(output, "{mantissa}e{exponent}");
        return;
    }
    let unsigned = mantissa.strip_prefix('-').unwrap_or(mantissa);
    if unsigned != mantissa {
        output.push('-');
    }
    let digits = unsigned.replace('.', "");
    if exponent < 0 {
        output.push_str("0.");
        output.extend(std::iter::repeat_n('0', (-exponent - 1) as usize));
        output.push_str(&digits);
    } else {
        let whole_digits = exponent as usize + 1;
        if let Some((whole, fraction)) = digits.split_at_checked(whole_digits)
            && !fraction.is_empty()
        {
            let _ = write!(output, "{whole}.{fraction}");
        } else {
            output.push_str(&digits);
            output.extend(std::iter::repeat_n(
                '0',
                whole_digits.saturating_sub(digits.len()),
            ));
            output.push_str(".0");
        }
    }
}

pub(super) fn object<'a, T: Deserialize<'a>>(raw: &'a RawValue) -> Option<T> {
    let json = raw.get();
    if !json.starts_with('{') {
        return None;
    }
    serde_json::from_str(json).ok()
}

// Serde can skip an unpaired surrogate inside a RawValue or an ignored field.
pub(super) fn unicode_escapes_are_paired(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut surrogates = memchr::memmem::find_iter(bytes, b"\\u").filter_map(|index| {
        let high = match bytes.get(index + 2..index + 4)? {
            [b'd' | b'D', b'8'..=b'9' | b'a'..=b'b' | b'A'..=b'B'] => true,
            [b'd' | b'D', b'c'..=b'f' | b'C'..=b'F'] => false,
            _ => return None,
        };
        let preceding_slashes = bytes[..index]
            .iter()
            .rev()
            .take_while(|&&b| b == b'\\')
            .count();
        (preceding_slashes % 2 == 0).then_some((index, high))
    });
    while let Some((index, high)) = surrogates.next() {
        if !high || surrogates.next() != Some((index + 6, false)) {
            return false;
        }
    }
    true
}
