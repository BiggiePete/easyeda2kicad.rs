use easyeda2kicad_rs::file_writer::KicadLibrary;
use easyeda2kicad_rs::kicad_models::KiSymbol;
use std::fs;
use std::path::PathBuf;

fn test_symbol(name: &str) -> KiSymbol {
    KiSymbol {
        name: name.to_string(),
        reference: "U".to_string(),
        footprint: "Test:FP".to_string(),
        datasheet: String::new(),
        lcsc_part: Some("C1".to_string()),
        is_extended: false,
        pins: vec![],
        rectangles: vec![],
        polylines: vec![],
        circles: vec![],
    }
}

fn make_temp_dir(test_name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "easyeda2kicad_rs_file_writer_{}_{}",
        std::process::id(),
        test_name
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("symbols")).unwrap();
    dir
}

fn write_lib(dir: &PathBuf, content: &str) {
    fs::write(dir.join("symbols/lib.kicad_sym"), content).unwrap();
}

fn read_lib(dir: &PathBuf) -> String {
    fs::read_to_string(dir.join("symbols/lib.kicad_sym")).unwrap()
}

fn crlf(text: &str) -> String {
    text.replace("\n", "\r\n")
}

/// Validates that the entire file is a single balanced `(kicad_symbol_lib ...)`
/// expression, ignoring parentheses inside quoted strings.
fn is_single_valid_root(content: &str) -> bool {
    let trimmed = content.trim_start_matches('\u{feff}').trim();
    if !trimmed.starts_with("(kicad_symbol_lib") || !trimmed.ends_with(')') {
        return false;
    }

    let bytes = trimmed.as_bytes();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut closed_at = None;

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
            b'(' => depth += 1,
            b')' => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
                if depth == 0 {
                    if closed_at.is_some() {
                        return false;
                    }
                    closed_at = Some(i);
                }
            }
            _ => {}
        }
    }

    depth == 0 && !in_string && closed_at == Some(bytes.len() - 1)
}

fn count_top_level_symbols(content: &str) -> usize {
    let bytes = content.as_bytes();
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut count = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'(' => {
                depth += 1;
                if depth == 2 && content[i..].starts_with("(symbol") {
                    count += 1;
                }
            }
            b')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }
    count
}

#[test]
fn creates_new_library_and_appends_subsequent_symbols() {
    let dir = make_temp_dir("create_and_append");
    let lib = KicadLibrary { path: dir.clone() };

    lib.add_symbol(&test_symbol("FIRST")).unwrap();
    let after_first = read_lib(&dir);
    assert!(is_single_valid_root(&after_first));
    assert!(after_first.contains("(symbol \"FIRST\""));
    assert_eq!(count_top_level_symbols(&after_first), 1);

    lib.add_symbol(&test_symbol("SECOND")).unwrap();
    let after_second = read_lib(&dir);
    assert!(is_single_valid_root(&after_second));
    assert!(after_second.contains("(symbol \"FIRST\""));
    assert!(after_second.contains("(symbol \"SECOND\""));
    assert_eq!(count_top_level_symbols(&after_second), 2);

    // Duplicate symbol names are skipped, not appended twice.
    lib.add_symbol(&test_symbol("FIRST")).unwrap();
    let after_duplicate = read_lib(&dir);
    assert!(is_single_valid_root(&after_duplicate));
    assert_eq!(count_top_level_symbols(&after_duplicate), 2);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn appends_to_crlf_library_without_corrupting_parens() {
    let dir = make_temp_dir("crlf_append");
    let existing = test_symbol("OLD").to_kicad_lib_entry();
    let content = format!(
        "(kicad_symbol_lib (version 20211014) (generator easyeda2kicad_rs)\r\n{}\r\n)\r\n",
        crlf(existing.trim_end())
    );
    write_lib(&dir, &content);
    assert!(is_single_valid_root(&content));

    let lib = KicadLibrary { path: dir.clone() };
    lib.add_symbol(&test_symbol("NEW")).unwrap();

    let updated = read_lib(&dir);
    assert!(
        is_single_valid_root(&updated),
        "Corrupted output:\n{}",
        updated
    );
    assert_eq!(count_top_level_symbols(&updated), 2);
    assert!(updated.contains("(symbol \"OLD\""));
    assert!(updated.contains("(symbol \"NEW\""));
    assert!(updated.contains("\r\n"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn appends_to_library_with_trailing_whitespace_or_missing_newline() {
    let existing = test_symbol("OLD").to_kicad_lib_entry();

    for (case, suffix) in [("no_newline", ")"), ("extra_newlines", ")\n\n  ")] {
        let dir = make_temp_dir(case);
        let content = format!(
            "(kicad_symbol_lib (version 20211014) (generator easyeda2kicad_rs)\n{}\n{}",
            existing.trim_end(),
            suffix
        );
        write_lib(&dir, &content);
        assert!(is_single_valid_root(&content));

        let lib = KicadLibrary { path: dir.clone() };
        lib.add_symbol(&test_symbol("NEW")).unwrap();

        let updated = read_lib(&dir);
        assert!(
            is_single_valid_root(&updated),
            "Corrupted output ({}):\n{}",
            case,
            updated
        );
        assert_eq!(count_top_level_symbols(&updated), 2);
        assert!(updated.contains("(symbol \"OLD\""));
        assert!(updated.contains("(symbol \"NEW\""));

        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn repairs_library_corrupted_by_old_append_and_adds_new_symbol() {
    let dir = make_temp_dir("repair_corrupted");
    let old_entry = crlf(test_symbol("OLD").to_kicad_lib_entry().trim_end());
    let broken_entry = crlf(test_symbol("BROKEN").to_kicad_lib_entry().trim_end());

    // Mirrors the exact corruption produced by the old `SeekFrom::End(-2)` append
    // when the existing library used CRLF line endings: the root closes before the
    // newly appended symbol, and a stray `)` follows it.
    let corrupted = format!(
        "(kicad_symbol_lib (version 20211014) (generator easyeda2kicad_rs)\r\n{}\r\n){}\r\n)\r\n",
        old_entry, broken_entry
    );
    write_lib(&dir, &corrupted);
    assert!(!is_single_valid_root(&corrupted));

    let lib = KicadLibrary { path: dir.clone() };
    lib.add_symbol(&test_symbol("NEW")).unwrap();

    let repaired = read_lib(&dir);
    assert!(
        is_single_valid_root(&repaired),
        "Repaired output still invalid:\n{}",
        repaired
    );
    assert_eq!(count_top_level_symbols(&repaired), 3);
    assert!(repaired.contains("(symbol \"OLD\""));
    assert!(repaired.contains("(symbol \"BROKEN\""));
    assert!(repaired.contains("(symbol \"NEW\""));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_detection_repairs_corrupted_library_without_readding_symbol() {
    let dir = make_temp_dir("repair_duplicate");
    let old_entry = crlf(test_symbol("OLD").to_kicad_lib_entry().trim_end());
    let broken_entry = crlf(test_symbol("BROKEN").to_kicad_lib_entry().trim_end());
    let corrupted = format!(
        "(kicad_symbol_lib (version 20211014) (generator easyeda2kicad_rs)\r\n{}\r\n){}\r\n)\r\n",
        old_entry, broken_entry
    );
    write_lib(&dir, &corrupted);

    let lib = KicadLibrary { path: dir.clone() };
    lib.add_symbol(&test_symbol("BROKEN")).unwrap();

    let repaired = read_lib(&dir);
    assert!(is_single_valid_root(&repaired));
    assert_eq!(count_top_level_symbols(&repaired), 2);
    assert!(repaired.contains("(symbol \"OLD\""));
    assert!(repaired.contains("(symbol \"BROKEN\""));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn parentheses_inside_quoted_strings_do_not_break_matching() {
    let dir = make_temp_dir("quoted_parens");
    let mut old = test_symbol("OLD");
    old.datasheet = "https://example.com/part(1).pdf".to_string();
    let existing = old.to_kicad_lib_entry();
    let content = format!(
        "(kicad_symbol_lib (version 20211014) (generator easyeda2kicad_rs)\n{}\n)\n",
        existing.trim_end()
    );
    write_lib(&dir, &content);
    assert!(is_single_valid_root(&content));

    let lib = KicadLibrary { path: dir.clone() };
    lib.add_symbol(&test_symbol("NEW")).unwrap();

    let updated = read_lib(&dir);
    assert!(is_single_valid_root(&updated));
    assert_eq!(count_top_level_symbols(&updated), 2);
    assert!(updated.contains("https://example.com/part(1).pdf"));

    let _ = fs::remove_dir_all(&dir);
}
