//! VS Code JSON/JSONC theme importer.
//!
//! Reads a VS Code workbench colour theme (including recursive local `"include"` files with cycle,
//! depth, and byte-budget guards) without executing extension code, and extracts an
//! [`ImportedPalette`] mapped onto Atelier's appearance and colour roles.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use gpui::Hsla;

use crate::color::parse_hex;
use crate::theme::Appearance;

/// Maximum cumulative bytes read across a theme and all its includes (4 MiB).
const MAX_BYTES: u64 = 4 * 1024 * 1024;
/// Maximum include nesting depth.
const MAX_DEPTH: usize = 16;

/// Palette extracted from a VS Code workbench colour theme.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedPalette {
    /// Display name of the imported theme.
    pub name: String,
    /// Light or dark appearance derived from `editor.background`.
    pub appearance: Appearance,
    /// Opaque editor background colour.
    pub background: Hsla,
    /// Primary accent colour, if present (`focusBorder`, `button.background`, etc.).
    pub accent: Option<Hsla>,
    /// Up to 8 categorical / track colours drawn from the terminal ANSI palette.
    pub categorical: [Option<Hsla>; 8],
    /// Signal colours (`[success, warning, danger, info]`).
    pub signals: [Option<Hsla>; 4],
}

/// Imports a VS Code JSON/JSONC theme from `path`, resolving local `"include"` chains safely.
pub fn import_vscode_theme(path: &Path) -> Result<ImportedPalette, String> {
    let mut remaining = MAX_BYTES;
    let (name, colors) = read_theme_file(path, 0, &mut remaining)?;
    let fallback_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported theme");
    build_palette(name.as_deref(), fallback_name, &colors)
}

/// Parses a single in-memory VS Code JSON/JSONC theme string (without following `"include"`).
pub fn parse_vscode_theme_str(text: &str, fallback_name: &str) -> Result<ImportedPalette, String> {
    let (name, _include, colors) = parse_theme_jsonc(text)?;
    build_palette(name.as_deref(), fallback_name, &colors)
}

fn build_palette(
    name: Option<&str>,
    fallback_name: &str,
    colors: &BTreeMap<String, String>,
) -> Result<ImportedPalette, String> {
    let color = |key: &str| colors.get(key).and_then(|raw| parse_vscode_color(raw));
    let background = color("editor.background")
        .filter(|c| c.a >= 0.999)
        .ok_or_else(|| "The theme must define an opaque editor.background colour.".to_string())?;

    let appearance = if background.l < 0.5 {
        Appearance::Dark
    } else {
        Appearance::Light
    };

    let display_name = name
        .filter(|n| !n.trim().is_empty() && !n.starts_with('%'))
        .unwrap_or(fallback_name)
        .trim()
        .chars()
        .take(80)
        .collect();

    let accent = [
        "focusBorder",
        "button.background",
        "activityBarBadge.background",
        "editorCursor.foreground",
    ]
    .into_iter()
    .filter_map(color)
    .find(|c| c.a > 0.0)
    .map(|c| background.blend(c));

    let cat_keys = [
        "terminal.ansiBlue",
        "terminal.ansiGreen",
        "terminal.ansiRed",
        "terminal.ansiYellow",
        "terminal.ansiMagenta",
        "terminal.ansiCyan",
        "terminal.ansiBrightYellow",
        "terminal.ansiBrightMagenta",
    ];
    let mut categorical = [None; 8];
    for (slot, key) in cat_keys.iter().enumerate() {
        categorical[slot] = color(key).map(|c| background.blend(c));
    }

    let sig_keys = [
        "terminal.ansiGreen",
        "editorWarning.foreground",
        "editorError.foreground",
        "terminal.ansiCyan",
    ];
    let mut signals = [None; 4];
    for (slot, key) in sig_keys.iter().enumerate() {
        signals[slot] = color(key).map(|c| background.blend(c));
    }

    Ok(ImportedPalette {
        name: display_name,
        appearance,
        background,
        accent,
        categorical,
        signals,
    })
}

fn read_theme_file(
    path: &Path,
    depth: usize,
    remaining: &mut u64,
) -> Result<(Option<String>, BTreeMap<String, String>), String> {
    if depth >= MAX_DEPTH {
        return Err("Theme includes are circular or nested too deeply.".into());
    }
    let mut text = String::new();
    File::open(path)
        .map_err(|error| format!("{}: {error}", path.display()))?
        .take(*remaining + 1)
        .read_to_string(&mut text)
        .map_err(|error| error.to_string())?;
    if text.len() as u64 > *remaining {
        return Err("Theme files exceed the 4 MiB import limit.".into());
    }
    *remaining -= text.len() as u64;

    let (name, include, mut colors) = parse_theme_jsonc(&text)?;
    if let Some(inc) = include {
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        let (inc_name, mut inherited) = read_theme_file(&parent.join(inc), depth + 1, remaining)?;
        inherited.extend(colors);
        colors = inherited;
        return Ok((name.or(inc_name), colors));
    }
    Ok((name, colors))
}

/// Parses `#RGB`, `#RGBA`, `#RRGGBB`, or `#RRGGBBAA` into [`Hsla`].
fn parse_vscode_color(raw: &str) -> Option<Hsla> {
    let hex_str = raw.trim().strip_prefix('#')?;
    match hex_str.len() {
        3 | 4 => {
            let chars: Vec<char> = hex_str.chars().collect();
            let r = u8::from_str_radix(&format!("{}{}", chars[0], chars[0]), 16).ok()?;
            let g = u8::from_str_radix(&format!("{}{}", chars[1], chars[1]), 16).ok()?;
            let b = u8::from_str_radix(&format!("{}{}", chars[2], chars[2]), 16).ok()?;
            let a = if chars.len() == 4 {
                u8::from_str_radix(&format!("{}{}", chars[3], chars[3]), 16).ok()? as f32 / 255.0
            } else {
                1.0
            };
            let base = parse_hex(&format!("#{r:02x}{g:02x}{b:02x}"))?;
            Some(Hsla { a, ..base })
        }
        6 => parse_hex(&format!("#{hex_str}")),
        8 => {
            let base = parse_hex(&format!("#{}", &hex_str[..6]))?;
            let a = u8::from_str_radix(&hex_str[6..8], 16).ok()? as f32 / 255.0;
            Some(Hsla { a, ..base })
        }
        _ => None,
    }
}

type ParsedThemeJsonc = (Option<String>, Option<String>, BTreeMap<String, String>);

/// Minimal dependency-free JSONC extractor for top-level `"name"`, `"include"`, and `"colors"`.
fn parse_theme_jsonc(raw: &str) -> Result<ParsedThemeJsonc, String> {
    let stripped = strip_jsonc_comments(raw.trim_start_matches('\u{feff}'));
    let bytes = stripped.as_bytes();
    let mut pos = 0usize;

    skip_ws(bytes, &mut pos);
    if bytes.get(pos) != Some(&b'{') {
        return Err("Expected a JSON object at top level.".into());
    }
    pos += 1;

    let mut name: Option<String> = None;
    let mut include: Option<String> = None;
    let mut colors = BTreeMap::new();

    loop {
        skip_ws(bytes, &mut pos);
        if bytes.get(pos) == Some(&b'}') || pos >= bytes.len() {
            break;
        }
        if bytes.get(pos) == Some(&b',') {
            pos += 1;
            continue;
        }
        let key = parse_json_string(bytes, &mut pos)?;
        skip_ws(bytes, &mut pos);
        if bytes.get(pos) != Some(&b':') {
            return Err("Expected ':' after object key.".into());
        }
        pos += 1;
        skip_ws(bytes, &mut pos);

        match key.as_str() {
            "name" => {
                if bytes.get(pos) == Some(&b'"') {
                    name = Some(parse_json_string(bytes, &mut pos)?);
                } else {
                    skip_json_value(bytes, &mut pos)?;
                }
            }
            "include" => {
                if bytes.get(pos) == Some(&b'"') {
                    include = Some(parse_json_string(bytes, &mut pos)?);
                } else {
                    skip_json_value(bytes, &mut pos)?;
                }
            }
            "colors" => {
                if bytes.get(pos) == Some(&b'{') {
                    pos += 1;
                    loop {
                        skip_ws(bytes, &mut pos);
                        if bytes.get(pos) == Some(&b'}') || pos >= bytes.len() {
                            if bytes.get(pos) == Some(&b'}') {
                                pos += 1;
                            }
                            break;
                        }
                        if bytes.get(pos) == Some(&b',') {
                            pos += 1;
                            continue;
                        }
                        let ckey = parse_json_string(bytes, &mut pos)?;
                        skip_ws(bytes, &mut pos);
                        if bytes.get(pos) != Some(&b':') {
                            return Err("Expected ':' in colors object.".into());
                        }
                        pos += 1;
                        skip_ws(bytes, &mut pos);
                        if bytes.get(pos) == Some(&b'"') {
                            let val = parse_json_string(bytes, &mut pos)?;
                            colors.insert(ckey, val);
                        } else {
                            skip_json_value(bytes, &mut pos)?;
                        }
                    }
                } else {
                    skip_json_value(bytes, &mut pos)?;
                }
            }
            _ => skip_json_value(bytes, &mut pos)?,
        }
    }

    Ok((name, include, colors))
}

fn strip_jsonc_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut in_string = false;
    let mut escape = false;

    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
}

fn parse_json_string(bytes: &[u8], pos: &mut usize) -> Result<String, String> {
    if bytes.get(*pos) != Some(&b'"') {
        return Err("Expected string literal.".into());
    }
    *pos += 1;
    let mut out = String::new();
    while *pos < bytes.len() {
        let b = bytes[*pos];
        *pos += 1;
        match b {
            b'"' => return Ok(out),
            b'\\' => {
                if *pos >= bytes.len() {
                    return Err("Unterminated escape sequence.".into());
                }
                let esc = bytes[*pos];
                *pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'u' if *pos + 4 <= bytes.len() => {
                        let hex = std::str::from_utf8(&bytes[*pos..*pos + 4])
                            .map_err(|_| "Invalid unicode escape.".to_string())?;
                        if let Ok(code) = u32::from_str_radix(hex, 16)
                            && let Some(ch) = char::from_u32(code)
                        {
                            out.push(ch);
                        }
                        *pos += 4;
                    }
                    other => out.push(other as char),
                }
            }
            other => {
                // Handle UTF-8 multi-byte sequences cleanly.
                let start = *pos - 1;
                let rest = std::str::from_utf8(&bytes[start..])
                    .map_err(|_| "Invalid UTF-8 in theme file.".to_string())?;
                if let Some(ch) = rest.chars().next() {
                    out.push(ch);
                    *pos = start + ch.len_utf8();
                } else {
                    out.push(other as char);
                }
            }
        }
    }
    Err("Unterminated string literal.".into())
}

fn skip_json_value(bytes: &[u8], pos: &mut usize) -> Result<(), String> {
    skip_ws(bytes, pos);
    match bytes.get(*pos) {
        Some(&b'"') => {
            let _ = parse_json_string(bytes, pos)?;
            Ok(())
        }
        Some(&b'{') => {
            *pos += 1;
            let mut depth = 1usize;
            while *pos < bytes.len() && depth > 0 {
                match bytes[*pos] {
                    b'"' => {
                        let _ = parse_json_string(bytes, pos)?;
                    }
                    b'{' => {
                        depth += 1;
                        *pos += 1;
                    }
                    b'}' => {
                        depth -= 1;
                        *pos += 1;
                    }
                    _ => *pos += 1,
                }
            }
            Ok(())
        }
        Some(&b'[') => {
            *pos += 1;
            let mut depth = 1usize;
            while *pos < bytes.len() && depth > 0 {
                match bytes[*pos] {
                    b'"' => {
                        let _ = parse_json_string(bytes, pos)?;
                    }
                    b'[' => {
                        depth += 1;
                        *pos += 1;
                    }
                    b']' => {
                        depth -= 1;
                        *pos += 1;
                    }
                    _ => *pos += 1,
                }
            }
            Ok(())
        }
        Some(_) => {
            while *pos < bytes.len()
                && !matches!(
                    bytes[*pos],
                    b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t'
                )
            {
                *pos += 1;
            }
            Ok(())
        }
        None => Err("Unexpected end of JSON.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_jsonc_theme_with_comments_and_trailing_commas() {
        let jsonc = r##"{
            // Dark theme sample
            "name": "Midnight Studio",
            "colors": {
                "editor.background": "#181a1f",
                "focusBorder": "#4c8dff",
                "terminal.ansiGreen": "#4ec994",
                "editorError.foreground": "#ff5c5c",
            },
            "tokenColors": [/* ignored */ { "scope": "comment" }],
        }"##;
        let palette = parse_vscode_theme_str(jsonc, "fallback").unwrap();
        assert_eq!(palette.name, "Midnight Studio");
        assert_eq!(palette.appearance, Appearance::Dark);
        assert!(palette.accent.is_some());
        assert!(palette.categorical[1].is_some());
        assert!(palette.signals[2].is_some());
    }

    #[test]
    fn detects_light_theme_and_rejects_transparent_background() {
        let light = r##"{ "colors": { "editor.background": "#f7f8fa" } }"##;
        let palette = parse_vscode_theme_str(light, "Daylight").unwrap();
        assert_eq!(palette.name, "Daylight");
        assert_eq!(palette.appearance, Appearance::Light);

        let transparent = r##"{ "colors": { "editor.background": "#181a1f80" } }"##;
        assert!(parse_vscode_theme_str(transparent, "Bad").is_err());
    }
}
