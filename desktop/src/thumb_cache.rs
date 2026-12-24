//! Recently decoded gallery thumbnails. Scrolling back, switching folders and
//! reopening a panel reuse these pixels instead of showing an empty tile first.
use slint::{Rgb8Pixel, SharedPixelBuffer};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

pub type Pixels = SharedPixelBuffer<Rgb8Pixel>;

// About 350 typical tiles, or some ten screens of the gallery.
const LIMIT: usize = 128 << 20;

#[derive(Default)]
struct Recent {
    images: HashMap<PathBuf, (Pixels, u64)>,
    order: BTreeMap<u64, PathBuf>,
    clock: u64,
    bytes: usize,
}

fn size(pixels: &Pixels) -> usize {
    pixels.as_bytes().len()
}

impl Recent {
    fn get(&mut self, path: &Path) -> Option<Pixels> {
        let (pixels, used) = self.images.get_mut(path)?;
        self.clock += 1;
        let key = self.order.remove(used)?;
        self.order.insert(self.clock, key);
        *used = self.clock;
        Some(pixels.clone())
    }

    fn remove(&mut self, path: &Path) {
        if let Some((pixels, used)) = self.images.remove(path) {
            self.order.remove(&used);
            self.bytes -= size(&pixels);
        }
    }

    fn put(&mut self, path: &Path, pixels: &Pixels, limit: usize) {
        self.remove(path);
        self.clock += 1;
        self.bytes += size(pixels);
        self.images
            .insert(path.to_owned(), (pixels.clone(), self.clock));
        self.order.insert(self.clock, path.to_owned());
        while self.bytes > limit {
            let Some(oldest) = self.order.first_key_value().map(|(_, p)| p.clone()) else {
                break;
            };
            self.remove(&oldest);
        }
    }
}

fn recent() -> std::sync::MutexGuard<'static, Recent> {
    static RECENT: OnceLock<Mutex<Recent>> = OnceLock::new();
    RECENT
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub fn get(path: &Path) -> Option<Pixels> {
    recent().get(path)
}

pub fn put(path: &Path, pixels: &Pixels) {
    recent().put(path, pixels, LIMIT);
}

/// A video poster can be rebuilt under the same name.
pub fn remove(path: &Path) {
    recent().remove(path);
}

pub fn clear() {
    *recent() = Recent::default();
}

#[test]
fn drops_the_least_recently_used_thumbnail() {
    let mut cache = Recent::default();
    let image = Pixels::new(10, 10);
    let [a, b, c] = ["a", "b", "c"].map(Path::new);
    cache.put(a, &image, 600);
    cache.put(b, &image, 600);
    assert!(cache.get(a).is_some());
    cache.put(c, &image, 600);
    assert!(cache.get(a).is_some() && cache.get(c).is_some());
    assert!(cache.get(b).is_none());
    assert_eq!((cache.bytes, cache.order.len()), (600, 2));
}
