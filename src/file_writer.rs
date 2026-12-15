use crate::error::{Error, Result};
use crate::kicad_models::*;
use std::fs::{self, File};
use std::io::Read;
use std::path::PathBuf;

const KICAD_SYM_HEADER: &str = "(kicad_symbol_lib (version 20211014) (generator easyeda2kicad_rs)";

/// Detects the line ending used by an existing file, defaulting to LF for new files.
fn detect_eol(content: &str) -> &'static str {
    if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

fn normalize_newlines(content: &str, eol: &str) -> String {
    let lf = content.replace("\r\n", "\n").replace('\r', "\n");
    if eol == "\n" {
        lf
    } else {
        lf.replace('\n', eol)
    }
}

/// Returns the byte index of the first non-whitespace character (skipping a UTF-8 BOM)
/// if the file starts with a KiCad symbol library root expression.
fn find_root_start(content: &str) -> Option<usize> {
    let mut i = if content.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let bytes = content.as_bytes();
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if content[i..].starts_with("(kicad_symbol_lib") {
        Some(i)
    } else {
        None
    }
}

/// Finds the matching closing parenthesis for the opening parenthesis at `open_index`.
/// Parentheses inside quoted strings (including escaped quotes) are ignored.
fn find_matching_paren(content: &str, open_index: usize) -> Option<usize> {
    let bytes = content.as_bytes();
    if bytes.get(open_index) != Some(&b'(') {
        return None;
    }

    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    for (i, &b) in bytes.iter().enumerate().skip(open_index) {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }

        match b {
            b'"' => in_string = true,
            b'(' => depth += 1,
            b')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }

    None
}

/// Parses the symbol name from an expression starting with `(symbol "name" ...)`.
fn parse_symbol_header_name(expr: &str) -> Option<String> {
    let rest = expr.strip_prefix('(')?.trim_start();
    let rest = rest.strip_prefix("symbol")?;

    let first = rest.chars().next()?;
    if !first.is_whitespace() {
        return None;
    }

    let rest = rest.trim_start().strip_prefix('"')?;
    let mut name = String::new();
    let mut escaped = false;

    for ch in rest.chars() {
        if escaped {
            name.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(name);
        } else {
            name.push(ch);
        }
    }

    None
}

/// Checks whether the library already contains a top-level symbol with the given name.
fn contains_symbol(content: &str, symbol_name: &str) -> bool {
    let bytes = content.as_bytes();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    for (i, &b) in bytes.iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }

        match b {
            b'"' => in_string = true,
            b'(' => {
                depth += 1;
                if depth == 2 {
                    if let Some(name) = parse_symbol_header_name(&content[i..]) {
                        if name == symbol_name {
                            return true;
                        }
                    }
                }
            }
            b')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }

    false
}

/// Normalizes an existing symbol library.
///
/// Older versions of this crate appended symbols by seeking a fixed number of bytes
/// from the end of the file, which corrupted files with CRLF line endings or trailing
/// whitespace by closing the root expression before the new symbol. This repairs that
/// layout by moving any trailing top-level `(symbol ...)` entries back inside the root
/// and dropping unmatched closing parentheses.
fn normalize_existing_library(content: &str) -> Result<String> {
    let root_start = find_root_start(content).ok_or_else(|| {
        Error::ParseError(
            "Existing symbol library does not start with a (kicad_symbol_lib ...) expression"
                .to_string(),
        )
    })?;
    let root_end = find_matching_paren(content, root_start).ok_or_else(|| {
        Error::ParseError("Existing symbol library has unbalanced parentheses".to_string())
    })?;

    let eol = detect_eol(content);
    let remainder = &content[root_end + 1..];

    let bytes = content.as_bytes();
    let mut extra_symbols: Vec<String> = Vec::new();
    let mut i = root_end + 1;

    while i < bytes.len() {
        match bytes[i] {
            b if b.is_ascii_whitespace() => i += 1,
            // Ignore stray closing parentheses left at top level by older buggy appends.
            b')' => i += 1,
            b'(' => {
                let end = find_matching_paren(content, i).ok_or_else(|| {
                    Error::ParseError(
                        "Trailing expression in symbol library has unbalanced parentheses"
                            .to_string(),
                    )
                })?;
                let expr = &content[i..=end];
                if parse_symbol_header_name(expr).is_some() {
                    extra_symbols.push(normalize_newlines(expr, eol));
                    i = end + 1;
                } else {
                    let preview: String = expr.chars().take(40).collect();
                    return Err(Error::ParseError(format!(
                        "Unexpected top-level expression in symbol library near: {}",
                        preview
                    )));
                }
            }
            _ => {
                let preview: String = remainder.chars().take(40).collect();
                return Err(Error::ParseError(format!(
                    "Unexpected trailing content in symbol library near: {}",
                    preview
                )));
            }
        }
    }

    // If the file is already valid and has no trailing symbols/parentheses, leave it untouched.
    if extra_symbols.is_empty() && remainder.trim().is_empty() {
        return Ok(content.to_string());
    }

    let prefix = content[root_start..root_end].trim_end();
    let mut rebuilt = String::new();
    rebuilt.push_str(prefix);
    for sym in &extra_symbols {
        rebuilt.push_str(eol);
        rebuilt.push_str(sym.trim_end_matches(['\r', '\n']));
    }
    rebuilt.push_str(eol);
    rebuilt.push(')');
    if content.ends_with('\n') {
        rebuilt.push_str(eol);
    }

    Ok(rebuilt)
}

/// Manages the output library structure.
pub struct KicadLibrary {
    pub path: PathBuf,
}

impl KicadLibrary {
    /// Creates the necessary directories for symbols, footprints, and 3D models.
    pub fn setup_directories(&self) -> Result<()> {
        fs::create_dir_all(self.path.join("footprints.pretty"))?;
        fs::create_dir_all(self.path.join("symbols"))?;
        fs::create_dir_all(self.path.join("3dmodels.3dshapes"))?;
        Ok(())
    }

    /// Adds a symbol to the symbol library file.
    pub fn add_symbol(&self, symbol: &KiSymbol) -> Result<()> {
        let lib_path = self.path.join("symbols/lib.kicad_sym");
        let symbol_content = symbol.to_kicad_lib_entry();

        let original = if lib_path.exists() {
            let mut content = String::new();
            File::open(&lib_path)?.read_to_string(&mut content)?;
            content
        } else {
            String::new()
        };

        let has_existing_content = !original.trim_start_matches('\u{feff}').trim().is_empty();
        let eol = if has_existing_content {
            detect_eol(&original)
        } else {
            "\n"
        };

        let current = if has_existing_content {
            normalize_existing_library(&original)?
        } else {
            format!("{}{eol}){eol}", KICAD_SYM_HEADER)
        };

        // --- Check for Duplicates ---
        if has_existing_content && contains_symbol(&current, &symbol.name) {
            // Persist any repair performed while normalizing the existing library.
            if current != original {
                fs::write(&lib_path, &current)?;
            }
            println!(
                "Symbol '{}' already exists in the library. Skipping.",
                symbol.name
            );
            return Ok(());
        }

        let root_start = find_root_start(&current).ok_or_else(|| {
            Error::ParseError("Generated symbol library is missing its root expression".to_string())
        })?;
        let root_end = find_matching_paren(&current, root_start).ok_or_else(|| {
            Error::ParseError("Generated symbol library has unbalanced parentheses".to_string())
        })?;

        let prefix = current[..root_end].trim_end();
        let normalized_symbol =
            normalize_newlines(symbol_content.trim_end_matches(['\r', '\n']), eol);

        let mut updated = String::with_capacity(current.len() + normalized_symbol.len() + 16);
        updated.push_str(prefix);
        updated.push_str(eol);
        updated.push_str(&normalized_symbol);
        updated.push_str(eol);
        updated.push(')');
        if !has_existing_content || original.ends_with('\n') {
            updated.push_str(eol);
        }

        fs::write(&lib_path, &updated)?;

        if has_existing_content {
            if current != original {
                println!(
                    "Repaired existing symbol library and appended symbol '{}'.",
                    symbol.name
                );
            } else {
                println!("Appended symbol '{}' to the existing library.", symbol.name);
            }
        } else {
            println!("Created new symbol library and added '{}'.", symbol.name);
        }

        Ok(())
    }

    /// Writes a footprint to its own .kicad_mod file.
    pub fn add_footprint(&self, footprint: &KiFootprint) -> Result<()> {
        let fp_path = self
            .path
            .join(format!("footprints.pretty/{}.kicad_mod", footprint.name));
        let content = footprint.to_kicad_mod_entry();
        fs::write(fp_path, content)?;
        Ok(())
    }

    /// Writes the 3D model files (.wrl, .step).
    pub fn add_3d_model(&self, model: &Ki3dModel) -> Result<()> {
        let base_path = self.path.join("3dmodels.3dshapes").join(&model.name);
        if let Some(wrl_data) = &model.wrl_data {
            fs::write(base_path.with_extension("wrl"), wrl_data)?;
        }
        if let Some(step_data) = &model.step_data {
            fs::write(base_path.with_extension("step"), step_data)?;
        }
        Ok(())
    }
}
