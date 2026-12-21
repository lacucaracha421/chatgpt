use image::{codecs::jpeg::JpegEncoder, Rgb, RgbImage};
use std::{env, fmt::Write, fs, path::PathBuf};

// Both executables embed the same media. Generation never runs during measurement.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var_os("CARGO_FEATURE_NATIVE").is_some()
    {
        println!("cargo:rerun-if-changed=lakomics.rc");
        println!("cargo:rerun-if-changed=../_tools/app/src-tauri/icons/icon.ico");
        embed_resource::compile_for("lakomics.rc", ["gallery-native"], embed_resource::NONE)
            .manifest_required()
            .expect("embed the Lakomics application icon");
    }
    // The Kone host links TaskDialogIndirect. The default Windows assembly
    // lacks that export, so the loader needs Common Controls v6 before main.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
        && env::var_os("CARGO_FEATURE_HOME_ACCOUNT").is_some()
    {
        println!("cargo:rustc-link-arg-bin=gallery-native=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bin=gallery-native=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut entries = String::from("&[\n");
    for variant in 0..28 {
        let (original, thumb) = pair(variant);
        fs::write(out.join(format!("asset-{variant}.jpg")), original).unwrap();
        fs::write(out.join(format!("thumbnail-{variant}.jpg")), thumb).unwrap();
        writeln!(entries, r#"(include_bytes!("asset-{variant}.jpg").as_slice(), include_bytes!("thumbnail-{variant}.jpg").as_slice()),"#).unwrap();
    }
    entries.push(']');
    fs::write(out.join("samples.rs"), entries).unwrap();
}

fn pair(variant: u32) -> (Vec<u8>, Vec<u8>) {
    let (width, height) = [
        (1200, 1600),
        (1600, 1000),
        (1280, 1280),
        (900, 1600),
        (1920, 1080),
        (1400, 1050),
        (1080, 1440),
    ][variant as usize % 7];
    let mut seed = variant + 19;
    let original = RgbImage::from_fn(width, height, |x, y| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let grain = seed >> 28;
        let u = x * 1024 / width;
        let v = y * 1024 / height;
        let ay = 240 + variant * 17;
        let ax = 200 + variant * 131 % 630;
        let horizon = 565 + u.abs_diff(ax) / 5;
        let light = if u.abs_diff(ax).pow(2) + v.abs_diff(ay).pow(2) < 140 * 140 {
            215
        } else if v > horizon {
            24 + (1024 - v) / 8 + ((u / 24 + v / 3) % 9)
        } else {
            70 + v / 6
        };
        let t = light + grain;
        let tint = (variant * 41) % 70;
        Rgb([
            (t * (175 + tint) / 240) as u8,
            (t * (218 - tint / 2) / 240) as u8,
            (t * (245 - tint) / 240) as u8,
        ])
    });
    let thumb = image::imageops::thumbnail(&original, width / 4, height / 4);
    (encode(&original), encode(&thumb))
}

fn encode(pixels: &RgbImage) -> Vec<u8> {
    let mut data = Vec::new();
    JpegEncoder::new_with_quality(&mut data, 89)
        .encode_image(pixels)
        .unwrap();
    data
}
