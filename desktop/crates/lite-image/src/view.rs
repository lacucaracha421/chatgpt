//! Lite View adds animated frames and Direct2D's premultiplied pixel layout.
use super::{decode_still, ImageLoader, TiffFallback, MAX_FRAME, MIB};
use image::{
    codecs::{gif::GifDecoder, webp::WebPDecoder},
    AnimationDecoder, ImageDecoder,
};
use std::{hash::Hash, io::Cursor};

#[derive(Clone)]
pub struct DecodedFrame {
    /// Premultiplied BGRA8 pixel buffer ready for Direct2D upload.
    pub bgra: Vec<u8>,
    pub delay_ms: u32,
}

#[derive(Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub frames: Vec<DecodedFrame>,
    pub file_bytes: u64,
}

impl DecodedImage {
    pub fn memory_bytes(&self) -> usize {
        self.frames.iter().map(|f| f.bgra.len()).sum()
    }
}

impl<K: Eq + Hash + Clone + Send + 'static> ImageLoader<K, DecodedImage> {
    pub fn for_view(
        budget_mb: usize,
        read: impl Fn(&K) -> Result<(Vec<u8>, String), String> + Send + Sync + 'static,
        notify: impl Fn() + Send + Sync + 'static,
        tiff: TiffFallback,
    ) -> Self {
        Self::start(
            budget_mb.max(32),
            2,
            move |key| {
                let (raw, ext) = read(key)?;
                let image = decode(&raw, &ext, tiff)?;
                let bytes = image.memory_bytes();
                Ok((image, bytes))
            },
            move |_, current| {
                if current {
                    notify();
                }
            },
        )
    }

    pub fn set_budget_mb(&self, mb: usize) {
        let mut st = self.shared.0.lock().unwrap();
        st.budget_bytes = mb.max(32).saturating_mul(MIB);
        st.trim();
    }
}

fn decode(raw: &[u8], ext: &str, tiff: TiffFallback) -> Result<DecodedImage, String> {
    let file_bytes = raw.len() as u64;
    if ext == "gif" {
        if let Ok(Some(anim)) = try_decode_animated_gif(raw, file_bytes) {
            return Ok(anim);
        }
    } else if ext == "webp" {
        if let Ok(Some(anim)) = try_decode_animated_webp(raw, file_bytes) {
            return Ok(anim);
        }
    }

    let rgba = decode_still(raw, tiff)?;
    let (width, height) = rgba.dimensions();
    let bgra = rgba_to_premultiplied_bgra(rgba.into_raw());

    Ok(DecodedImage {
        width,
        height,
        frames: vec![DecodedFrame { bgra, delay_ms: 0 }],
        file_bytes,
    })
}

fn try_decode_animated_gif(raw: &[u8], file_bytes: u64) -> Result<Option<DecodedImage>, String> {
    let decoder = GifDecoder::new(Cursor::new(raw)).map_err(|e| e.to_string())?;
    let (width, height) = decoder.dimensions();
    decode_animation_frames(decoder, width, height, file_bytes)
}

fn try_decode_animated_webp(raw: &[u8], file_bytes: u64) -> Result<Option<DecodedImage>, String> {
    let decoder = WebPDecoder::new(Cursor::new(raw)).map_err(|e| e.to_string())?;
    if !decoder.has_animation() {
        return Ok(None);
    }
    let (width, height) = decoder.dimensions();
    decode_animation_frames(decoder, width, height, file_bytes)
}

fn decode_animation_frames<'a, D: AnimationDecoder<'a> + ImageDecoder>(
    mut decoder: D,
    width: u32,
    height: u32,
    file_bytes: u64,
) -> Result<Option<DecodedImage>, String> {
    // Cap decoded animation frames at ~64 MiB to stay lightweight.
    let frame_bytes = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    if frame_bytes == 0 || frame_bytes > MAX_FRAME {
        return Ok(None);
    }
    decoder
        .set_limits(image::Limits::default())
        .map_err(|e| e.to_string())?;
    let max_frames = (64 * MIB / frame_bytes).clamp(1, 300);

    let mut frames = Vec::new();
    for frame_res in decoder.into_frames().take(max_frames) {
        let frame = frame_res.map_err(|e| e.to_string())?;
        let (num, den) = frame.delay().numer_denom_ms();
        let delay_ms = if den == 0 { 100 } else { (num / den).max(20) };
        let rgba = frame.into_buffer();
        let bgra = rgba_to_premultiplied_bgra(rgba.into_raw());
        frames.push(DecodedFrame { bgra, delay_ms });
    }

    if frames.len() <= 1 {
        return Ok(None);
    }

    Ok(Some(DecodedImage {
        width,
        height,
        frames,
        file_bytes,
    }))
}

#[inline]
fn rgba_to_premultiplied_bgra(mut buf: Vec<u8>) -> Vec<u8> {
    for px in buf.chunks_exact_mut(4) {
        let r = px[0];
        let g = px[1];
        let b = px[2];
        let a = px[3];
        if a == 255 {
            px[0] = b;
            px[2] = r;
        } else if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        } else {
            let a16 = a as u16;
            px[0] = ((b as u16 * a16 + 127) / 255) as u8;
            px[1] = ((g as u16 * a16 + 127) / 255) as u8;
            px[2] = ((r as u16 * a16 + 127) / 255) as u8;
        }
    }
    buf
}
