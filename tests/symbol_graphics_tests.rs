use easyeda2kicad_rs::converter::convert_symbol;
use easyeda2kicad_rs::importer::import_symbol;
use serde_json::{Value, json};

fn make_cad_data(shapes: Vec<&str>) -> Value {
    json!({
        "dataStr": {
            "head": {
                "x": 390,
                "y": 310,
                "c_para": {
                    "name": "TEST_LED",
                    "pre": "U?",
                    "package": "TEST_FP",
                    "JLCPCB Part Class": "Extended Part"
                }
            },
            "shape": shapes
        },
        "lcsc": {
            "url": "https://www.lcsc.com/product-detail/C19171342.html",
            "number": "C19171342"
        }
    })
}

fn balanced_parentheses(content: &str) -> bool {
    let bytes = content.as_bytes();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for &b in bytes {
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
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

#[test]
fn imports_easyeda_polylines_paths_and_polygons_as_kicad_graphics() {
    let shapes = vec![
        // Closed triangle path (PT)
        "PT~M 384 277 L 388 279 L 386 281 Z ~#880000~1~0~none~gge38~0~",
        // Open polyline (PL)
        "PL~395 290 390 290~#880000~1~0~none~gge46~0",
        // Filled polygon (PG)
        "PG~10 10 7 5 4 9~#880000~1~0~#880000~gge26~0",
        // Circle (C)
        "C~400~300~5~#880000~1~0~none~gge50~0",
        // One pin (P)
        "P~show~0~1~380~290~180~gge50~0^^380~290^^M 380 290 h 10~#880000^^0~393~293~0~1~start~~~#0000FF^^0~387~289~0~1~end~~~#0000FF^^0~387~290^^0~M 390 293 L 393 290 L 390 287",
    ];

    let ee_symbol = import_symbol(&make_cad_data(shapes)).unwrap();
    assert_eq!(ee_symbol.pins.len(), 1);
    assert_eq!(ee_symbol.polylines.len(), 3);
    assert_eq!(ee_symbol.circles.len(), 1);

    // Triangle path is closed (first point repeated) and not filled.
    let triangle = &ee_symbol.polylines[0];
    assert_eq!(triangle.points.len(), 4);
    assert_eq!(triangle.points.first(), triangle.points.last());
    assert!(triangle.closed);
    assert!(!triangle.filled);

    // Open polyline stays open; polygon is closed and filled.
    let polyline = &ee_symbol.polylines[1];
    assert!(!polyline.closed);
    let polygon = &ee_symbol.polylines[2];
    assert!(polygon.closed);
    assert!(polygon.filled);

    let ki_symbol = convert_symbol(ee_symbol).unwrap();
    assert_eq!(ki_symbol.polylines.len(), 3);
    assert_eq!(ki_symbol.circles.len(), 1);
    // Closed paths have their first point repeated at the end for KiCad.
    assert_eq!(ki_symbol.polylines[0].points.len(), 4);

    let exported = ki_symbol.to_kicad_lib_entry();
    assert_eq!(exported.matches("(polyline ").count(), 3);
    assert_eq!(exported.matches("(circle ").count(), 1);
    assert!(exported.contains("(fill (type background))"));
    assert!(exported.contains("(fill (type none))"));
    assert!(
        balanced_parentheses(&exported),
        "Invalid KiCad output:\n{}",
        exported
    );
}

#[test]
fn imports_c19171342_symbol_graphics() {
    // Exact EasyEDA symbol shapes for LCSC C19171342 (RGB LED).
    let shapes = vec![
        "PT~M 384 277 L 388 279 L 386 281 Z ~#880000~1~0~none~gge38~0~",
        "PT~M 388 273 L 392 275 L 390 277 Z ~#880000~1~0~none~gge39~0~",
        "PL~391 284 387 280~#880000~1~0~#880000~gge40~0",
        "PL~395 280 391 276~#880000~1~0~#880000~gge41~0",
        "PL~395 290 390 290~#880000~1~0~none~gge46~0",
        "PL~390 340 410 340 410 290 405 290~#880000~1~0~none~gge47~0",
        "PL~395 283 395 297~#880000~1~0~none~gge48~0",
        "PT~M 405 283 L 395 290 L 405 297 Z ~#880000~1~0~none~gge49~0~",
        "P~show~0~1~380~290~180~gge50~0^^380~290^^M 380 290 h 10~#880000^^0~393~293~0~1~start~~~#0000FF^^0~387~289~0~1~end~~~#0000FF^^0~387~290^^0~M 390 293 L 393 290 L 390 287",
        "P~show~0~3~380~340~180~gge57~0^^380~340^^M 380 340 h 10~#880000^^0~393~343~0~3~start~~~#0000FF^^0~387~339~0~3~end~~~#0000FF^^0~387~340^^0~M 390 343 L 393 340 L 390 337",
        "P~show~0~2~380~310~180~gge64~0^^380~310^^M 380 310 h 10~#880000^^0~393~313~0~2~start~~~#0000FF^^0~387~309~0~2~end~~~#0000FF^^0~387~310^^0~M 390 313 L 393 310 L 390 307",
        "PT~M 405 303 L 395 310 L 405 317 Z ~#880000~1~0~none~gge85~0~",
        "PL~395 303 395 317~#880000~1~0~none~gge88~0",
        "PL~410 310 405 310~#880000~1~0~none~gge91~0",
        "PL~395 310 390 310~#880000~1~0~none~gge94~0",
        "PL~395 300 391 296~#880000~1~0~#880000~gge97~0",
        "PL~391 304 387 300~#880000~1~0~#880000~gge100~0",
        "PT~M 388 293 L 392 295 L 390 297 Z ~#880000~1~0~none~gge103~0~",
        "PT~M 384 297 L 388 299 L 386 301 Z ~#880000~1~0~none~gge106~0~",
        "P~show~0~4~380~330~180~gge112~0^^380~330^^M 380 330 h 10~#880000^^0~393~333~0~4~start~~~#0000FF^^0~387~329~0~4~end~~~#0000FF^^0~387~330^^0~M 390 333 L 393 330 L 390 327",
        "PT~M 405 323 L 395 330 L 405 337 Z ~#880000~1~0~none~gge133~0~",
        "PL~395 323 395 337~#880000~1~0~none~gge136~0",
        "PL~410 330 405 330~#880000~1~0~none~gge139~0",
        "PL~395 330 390 330~#880000~1~0~none~gge142~0",
        "PL~395 320 391 316~#880000~1~0~#880000~gge145~0",
        "PL~391 324 387 320~#880000~1~0~#880000~gge148~0",
        "PT~M 388 313 L 392 315 L 390 317 Z ~#880000~1~0~none~gge151~0~",
        "PT~M 384 317 L 388 319 L 386 321 Z ~#880000~1~0~none~gge154~0~",
    ];

    let ee_symbol = import_symbol(&make_cad_data(shapes)).unwrap();
    assert_eq!(ee_symbol.pins.len(), 4);
    // 9 PT path shapes + 15 PL polylines = 24 graphics.
    assert_eq!(ee_symbol.polylines.len(), 24);

    let ki_symbol = convert_symbol(ee_symbol).unwrap();
    assert_eq!(ki_symbol.pins.len(), 4);
    assert_eq!(ki_symbol.polylines.len(), 24);

    let exported = ki_symbol.to_kicad_lib_entry();
    assert_eq!(exported.matches("(polyline ").count(), 24);
    assert!(!exported.contains("NaN"));
    assert!(
        balanced_parentheses(&exported),
        "Invalid KiCad output:\n{}",
        exported
    );
}
