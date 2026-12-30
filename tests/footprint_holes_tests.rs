use easyeda2kicad_rs::converter::convert_footprint;
use easyeda2kicad_rs::importer::import_footprint;
use serde_json::{Value, json};

fn make_footprint_data(shapes: Vec<&str>) -> Value {
    json!({
        "packageDetail": {
            "title": "USB-C-SMD_G-SWITCH_GT-USB-7010ASV",
            "dataStr": {
                "head": {
                    "x": 4001.2441,
                    "y": 2998.0699
                },
                "shape": shapes
            }
        }
    })
}

#[test]
fn imports_easyeda_holes_as_non_plated_mounting_holes() {
    // Exact shapes from LCSC C2988369 (plus one pad to exercise centering).
    let shapes = vec![
        "PAD~RECT~3988.646~2988.621~2.3622~4.8819~1~~A1B12~0~3987.4645 2986.1801 3989.8267 2986.1801 3989.8267 2991.0619 3987.4645 2991.0619~0~gge1005~0~~Y~0~-393.7~0.1969~3988.6458,2988.621",
        "HOLE~4012.622~2993.03~1.2795~gge966~0",
        "HOLE~3989.827~2993.03~1.2795~gge969~0",
    ];

    let ee_footprint = import_footprint(&make_footprint_data(shapes)).unwrap();
    assert_eq!(ee_footprint.holes.len(), 2);
    assert_eq!(ee_footprint.holes[0].center_x, 4012.622);
    assert_eq!(ee_footprint.holes[0].center_y, 2993.03);
    assert_eq!(ee_footprint.holes[0].radius, 1.2795);
    assert_eq!(ee_footprint.holes[1].center_x, 3989.827);

    let ki_footprint = convert_footprint(ee_footprint, None).unwrap();
    assert_eq!(ki_footprint.holes.len(), 2);
    assert!((ki_footprint.holes[0].diameter - 0.65).abs() < 0.001);
    assert!((ki_footprint.holes[1].diameter - 0.65).abs() < 0.001);

    // With a single pad the footprint center is the pad center, so the holes
    // must be positioned relative to that same origin.
    let expected_x = (4012.622 - 3988.646) * 0.254;
    let expected_y = (2993.03 - 2988.621) * 0.254;
    assert!((ki_footprint.holes[0].pos.0 - expected_x).abs() < 0.001);
    assert!((ki_footprint.holes[0].pos.1 - expected_y).abs() < 0.001);

    let exported = ki_footprint.to_kicad_mod_entry();
    assert_eq!(exported.matches("np_thru_hole").count(), 2);
    assert_eq!(exported.matches("(drill 0.65)").count(), 2);
    assert!(exported.contains("(pad \"\" np_thru_hole circle"));
}

#[test]
fn imports_c221664_switch_mounting_holes() {
    // Exact shapes from LCSC C221664 (switch with two 1.1 mm mounting holes).
    let shapes = vec![
        "PAD~RECT~3990~2995.276~3.937~6.2992~1~~1~0~3988.0315 2992.126 3991.9685 2992.126 3991.9685 2998.4252 3988.0315 2998.4252~0~gge26~0~~Y~0~0~0.2~3990,2995.276",
        "PAD~RECT~4010~2995.276~3.937~6.2992~1~~3~0~4008.0315 2992.126 4011.9685 2992.126 4011.9685 2998.4252 4008.0315 2998.4252~0~gge35~0~~Y~0~0~0.2~4010,2995.276",
        "HOLE~3986.614~3000~2.1654~gge50~0",
        "HOLE~4013.386~3000~2.1654~gge58~0",
    ];

    let ee_footprint = import_footprint(&make_footprint_data(shapes)).unwrap();
    assert_eq!(ee_footprint.holes.len(), 2);

    let ki_footprint = convert_footprint(ee_footprint, None).unwrap();
    assert_eq!(ki_footprint.pads.len(), 2);
    assert_eq!(ki_footprint.holes.len(), 2);
    assert!((ki_footprint.holes[0].diameter - 1.1).abs() < 0.001);
    assert!((ki_footprint.holes[0].pos.0 + 3.4).abs() < 0.001);
    assert!((ki_footprint.holes[1].pos.0 - 3.4).abs() < 0.001);

    let exported = ki_footprint.to_kicad_mod_entry();
    assert_eq!(exported.matches("np_thru_hole").count(), 2);
    assert_eq!(exported.matches("(drill 1.1)").count(), 2);
}
