//! Generate the same local JPEG corpus for the WebView2 and Slint trials.
use image::{codecs::jpeg::JpegEncoder, ImageResult, Rgb, RgbImage};
use std::{
    env,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    thread,
    time::Instant,
};

const COUNT: usize = 1008;
const SIZES: [(u32, u32); 7] = [
    (1200, 1600),
    (1600, 1000),
    (1280, 1280),
    (900, 1600),
    (1920, 1080),
    (1400, 1050),
    (1080, 1440),
];

type Color = [u8; 3];
// Upper sky, horizon, sun, near ridge. The layers recede into the horizon.
const PALETTES: [[Color; 4]; 8] = [
    [
        [45, 61, 110],
        [253, 158, 104],
        [255, 237, 183],
        [30, 27, 61],
    ],
    [
        [17, 97, 113],
        [178, 223, 207],
        [254, 236, 175],
        [11, 43, 62],
    ],
    [[56, 36, 89], [243, 153, 169], [255, 215, 167], [43, 22, 57]],
    [
        [31, 80, 145],
        [178, 209, 237],
        [253, 248, 222],
        [13, 38, 72],
    ],
    [
        [118, 60, 70],
        [255, 193, 120],
        [255, 233, 177],
        [64, 35, 47],
    ],
    [[20, 27, 68], [119, 139, 206], [242, 248, 255], [13, 18, 43]],
    [
        [62, 98, 103],
        [242, 216, 168],
        [255, 250, 202],
        [17, 52, 52],
    ],
    [
        [125, 82, 156],
        [255, 174, 127],
        [255, 237, 199],
        [36, 27, 73],
    ],
];

fn blend(a: Color, b: Color, amount: f32) -> Color {
    std::array::from_fn(|i| (a[i] as f32 * (1.0 - amount) + b[i] as f32 * amount) as u8)
}

fn landscape(index: usize, width: u32, height: u32) -> RgbImage {
    // Each size occurs 144 times. Permute a 12 by 12 grid so consecutive
    // images differ and every disc has a unique location within its size.
    let slot = (index / SIZES.len() * 61 + 23) % 144;
    let sx = 0.18 + (slot % 12) as f32 * 0.058;
    let sy = 0.16 + (slot / 12) as f32 * 0.018;
    let radius = (0.07 + (index * 13 % 11) as f32 * 0.006) * width.min(height) as f32;
    let [sky, light, sun, ink] = PALETTES[index % PALETTES.len()];
    let phase = index as f32 * 2.39996;
    let water = 0.70 + (index * 17 % 12) as f32 * 0.01;
    let ridges = [0.34, 0.57, 0.82, 1.0].map(|amount| blend(light, ink, amount));

    // Evaluate the landscape profile once per column, keeping per-pixel work small.
    let columns: Vec<[f32; 4]> = (0..width)
        .map(|x| {
            let u = x as f32 / width as f32;
            std::array::from_fn(|layer| {
                let t = u * (6.0 + (index % 5) as f32) + phase + layer as f32 * 4.4;
                let detail = 0.017 * (t * 3.3).sin() + 0.006 * (t * 12.7).cos();
                if layer == 3 {
                    0.91 + 0.14 * t.sin() + detail
                } else {
                    0.47 + layer as f32 * 0.084 + 0.10 * t.sin() + detail
                }
            })
        })
        .collect();
    let mut pixels = RgbImage::new(width, height);
    for (y, row) in pixels.rows_mut().enumerate() {
        let v = y as f32 / height as f32;
        let background = blend(sky, light, (v / 0.57).min(1.0));
        let dy = y as f32 - sy * height as f32;
        let lake = (v - water) / (1.0 - water);
        let reflection = (v * 700.0 + phase).sin();
        let surface = blend(light, ink, 0.32 + 0.48 * lake + 0.035 * reflection);
        let glint = blend(sun, surface, 0.10 + 0.74 * lake);
        for (x, (pixel, profile)) in row.zip(&columns).enumerate() {
            let dx = x as f32 - sx * width as f32;
            let mut color = if v >= water {
                if reflection > -0.2 && dx.abs() < radius * (0.6 + reflection * 0.5 + lake) {
                    glint
                } else {
                    surface
                }
            } else if dx * dx + dy * dy < radius * radius {
                sun
            } else {
                background
            };
            for i in 0..4 {
                if v >= profile[i] && (v < water || i == 3) {
                    color = ridges[i];
                }
            }
            *pixel = Rgb(color);
        }
    }
    pixels
}

fn write_pair(root: &Path, index: usize) -> ImageResult<()> {
    let (w, h) = SIZES[index % SIZES.len()];
    for (kind, width, height) in [("asset", w * 2, h * 2), ("thumbnail", w / 4, h / 4)] {
        let path = root.join(format!("{kind}-{index}.jpg"));
        let mut writer = BufWriter::new(File::create_new(path)?);
        let pixels = landscape(index, width, height);
        JpegEncoder::new_with_quality(&mut writer, 90).encode_image(&pixels)?;
        writer.flush()?;
    }
    Ok(())
}

fn main() -> ImageResult<()> {
    let mut args = env::args_os().skip(1);
    let (Some(target), None) = (args.next(), args.next()) else {
        eprintln!("Usage: gallery-fixture NEW_DIRECTORY");
        std::process::exit(2);
    };
    let root = PathBuf::from(target);
    fs::create_dir(&root)?;
    let start = Instant::now();
    let workers = thread::available_parallelism().map_or(1, |n| n.get().min(4));
    thread::scope(|scope| {
        let mut handles = Vec::new();
        for worker in 0..workers {
            let root = &root;
            handles.push(scope.spawn(move || {
                for i in (worker..COUNT).step_by(workers) {
                    write_pair(root, i)?;
                }
                Ok::<_, image::ImageError>(())
            }));
        }
        for handle in handles {
            handle.join().expect("fixture worker panicked")?;
        }
        Ok::<_, image::ImageError>(())
    })?;
    println!(
        "Wrote {COUNT} JPEG pairs in {:.1}s to {}",
        start.elapsed().as_secs_f64(),
        root.display()
    );
    Ok(())
}
