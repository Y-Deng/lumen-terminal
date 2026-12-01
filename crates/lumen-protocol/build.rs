use std::{env, fs, path::PathBuf};

fn main() {
    let source = "../../integrations/display-metrics.json";
    println!("cargo:rerun-if-changed={source}");
    let values: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(source).unwrap()).unwrap();
    let mut output = String::new();
    for (key, name) in [
        ("cell_width", "CELL_W"),
        ("cell_height", "CELL_H"),
        ("font_size", "FONT_SIZE"),
        ("text_baseline", "TEXT_BASELINE"),
        ("rich_pixel_ratio", "RICH_PIXEL_RATIO"),
        ("math_raster_scale", "MATH_RASTER_SCALE"),
    ] {
        let value = values[key]
            .as_f64()
            .expect("Missing numeric display metric");
        assert!(value.is_finite() && value > 0. && value <= 256.);
        output.push_str(&format!("pub const {name}: f32 = {value:?}_f64 as f32;\n"));
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("metrics.rs"),
        output,
    )
    .unwrap();
}
