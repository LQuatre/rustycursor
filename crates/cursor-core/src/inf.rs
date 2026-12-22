//! Reads a pack's `.inf` as text. It is never run.

use std::collections::{BTreeMap, HashMap};

use crate::role::Role;

/// A real `.inf` has a few thousand bytes; a larger file is not read.
pub const MAX_FILE: u64 = 256 * 1024;
/// What the names in one line may add to it.
const MAX_LINE: usize = 16 * 1024;

/// What an `.inf` says about its pack. Files are bare names, without any folder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inf {
    pub name: Option<String>,
    /// From the lines that name a role.
    pub declared: BTreeMap<Role, String>,
    /// From the scheme line, in its order. Some packs get this order wrong.
    pub positional: Vec<String>,
}

/// An `.inf`'s text: UTF-16 or UTF-8, else the Western Windows code page.
pub fn decode(bytes: &[u8]) -> String {
    if let Some((encoding, bom)) = encoding_rs::Encoding::for_bom(bytes) {
        return encoding.decode_without_bom_handling(&bytes[bom..]).0.into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
    }
}

pub fn parse(text: &str) -> Inf {
    let lines = logical_lines(text);
    let strings = strings(&lines);
    let mut inf = Inf::default();
    for line in &lines {
        let raw = fields(line);
        if !matches!(raw[0].to_ascii_uppercase().as_str(), "HKCU" | "HKLM") {
            continue;
        }
        let mut left = MAX_LINE;
        let fields: Vec<String> = raw.iter().map(|f| expand(f, &strings, &mut left)).collect();
        let [_root, key, value, _flags, data @ ..] = fields.as_slice() else {
            continue;
        };
        if data.is_empty() {
            continue;
        }
        let key = key.to_ascii_lowercase();
        if key.ends_with(r"control panel\cursors\schemes") {
            if !value.is_empty() {
                inf.name = Some(value.clone());
            }
            inf.positional = data.join(",").split(',').map(file_name).collect();
        } else if key.ends_with(r"control panel\cursors")
            && let Some(role) = Role::from_reg_name(value)
            && !file_name(&data[0]).is_empty()
        {
            inf.declared.insert(role, file_name(&data[0]));
        }
    }
    if inf.name.is_none() {
        inf.name = strings.get("scheme_name").filter(|s| !s.is_empty()).cloned();
    }
    inf
}

/// Lines without comments, with `\`-continued lines joined.
fn logical_lines(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for raw in text.lines() {
        let mut quoted = false;
        let end = raw.char_indices().find(|&(_, c)| {
            quoted ^= c == '"';
            c == ';' && !quoted
        });
        let line = raw[..end.map_or(raw.len(), |(i, _)| i)].trim();
        if let Some(start) = line.strip_suffix('\\') {
            current.push_str(start);
            continue;
        }
        current.push_str(line);
        out.push(std::mem::take(&mut current));
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// The `[Strings]` section, keys in lower case.
fn strings(lines: &[String]) -> HashMap<String, String> {
    let mut inside = false;
    let mut out = HashMap::new();
    for line in lines {
        if line.starts_with('[') {
            inside = line.eq_ignore_ascii_case("[strings]");
        } else if inside && let Some((k, v)) = line.split_once('=') {
            out.insert(k.trim().to_ascii_lowercase(), v.trim().trim_matches('"').to_owned());
        }
    }
    out
}

fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            _ => out.last_mut().expect("never empty").push(c),
        }
    }
    out.iter().map(|f| f.trim().to_owned()).collect()
}

/// Replaces `%name%`; a name `[Strings]` does not have (`%10%`, the Windows folder) stays.
/// `left` is what the line may still grow by: after that, names stay too.
fn expand(text: &str, strings: &HashMap<String, String>, left: &mut usize) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let known = after
            .find('%')
            .and_then(|end| Some((end, strings.get(&after[..end].to_ascii_lowercase())?)));
        match known {
            Some((end, value)) if value.len() <= *left => {
                *left -= value.len();
                out.push_str(value);
                rest = &after[end + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or_default().trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::role::Role;

    #[test]
    fn utf16_and_ansi_inf_decode() {
        let text = "SCHEME_NAME = \"Thème\"";
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(decode(&utf16), text);
        assert_eq!(decode(b"SCHEME_NAME = \"Th\xE8me\""), text);
        assert_eq!(decode(text.as_bytes()), text);
    }

    #[test]
    fn a_bibata_inf_is_read() {
        let inf = parse(&decode(include_bytes!("../tests/fixtures/bibata.inf")));
        assert_eq!(inf.name.as_deref(), Some("Bibata-Modern-Ice-Regular Cursors"));
        assert_eq!(inf.declared[&Role::No], "Unavailable.cur");
        assert_eq!(inf.declared.len(), 17);
        assert_eq!(inf.positional[0], "Pointer.cur");
    }

    #[test]
    fn a_path_is_reduced_to_its_file_name() {
        let inf = parse("[R]\nHKCU,\"Control Panel\\Cursors\",Arrow,0x20000,\"C:\\Windows\\..\\evil\\a.cur\" ; note");
        assert_eq!(inf.declared[&Role::Arrow], "a.cur");
    }

    #[test]
    fn continued_lines_are_joined() {
        let inf = parse("[R]\nHKCU,\"Control Panel\\Cursors\\Schemes\",\"X\",,\"a.cur,\\\n,c.ani\"");
        assert_eq!(inf.positional, ["a.cur", "", "c.ani"]);
        assert_eq!(inf.name.as_deref(), Some("X"));
    }

    #[test]
    fn an_inf_made_to_grow_stays_small() {
        let long = "x".repeat(6_000);
        let line = format!(
            "HKCU,\"Control Panel\\Cursors\\Schemes\",\"N\",,\"{}\"",
            "%a%".repeat(4_000)
        );
        let inf = parse(&format!("[r]\n{line}\n[Strings]\na={long}\n"));
        assert!(inf.positional.iter().map(String::len).sum::<usize>() < 200_000);
    }
}
