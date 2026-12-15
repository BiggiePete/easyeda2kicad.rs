use easyeda2kicad_rs::import_component;
use std::{path::Path, time::Instant};

#[tokio::main]
async fn main() {
    println!("Hello World!");
    let lcsc_ids = vec![
        "C456018",
        "C22392644",
        "C324124",
        "C8952",
        "C2040",
        "C5659",
        "C2057889",
        "C42371095",
        "C5452091",
        "C209907",
        "C8270",
        "C94355",
        "C1518762",
        "C1002",
        "C3012622",
        "C3001531",
        "C128958",  // part with complex silk screen
        "C2939557", // part with Oval holes
    ]; // Example LCSC IDs

    let start_time = Instant::now();
    for lcsc_id in &lcsc_ids {
        let entry_start_time = Instant::now();
        match import_component(lcsc_id, Path::new("example_lib")).await {
            Ok(_) => println!("Imported component: {:}", lcsc_id),
            Err(e) => eprintln!("Error importing component: {}", e),
        }

        println!("Got entry in : {:?}\n\n\n", entry_start_time.elapsed());
    }
    println!(
        "Got {:?} Entries in : {:?}",
        &lcsc_ids.len(),
        start_time.elapsed()
    );
}
