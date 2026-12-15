//! Two-worker, target-first image cache shared by Lakomics and Lite View.
use image::{metadata::Orientation, DynamicImage, ImageDecoder, ImageReader, RgbaImage};
use std::{
    borrow::Borrow,
    collections::{HashMap, VecDeque},
    hash::Hash,
    io::Cursor,
    sync::{Arc, Condvar, Mutex},
    thread,
};

#[cfg(feature = "lite-view")]
mod view;
#[cfg(feature = "lite-view")]
pub use view::{DecodedFrame, DecodedImage};

const MIB: usize = 1024 * 1024;
const MAX_FRAME: usize = 512 * MIB;

pub enum ImageLookup<I = RgbaImage> {
    Ready(Arc<I>),
    Loading,
    Error(String),
}

struct CacheEntry<I> {
    image: Arc<I>,
    last_used: u64,
    bytes: usize,
}

struct State<K, I> {
    shutdown: bool,
    tick: u64,
    budget_bytes: usize,
    keep_min: usize,
    target: Option<K>,
    desired: Vec<K>,
    pending: VecDeque<K>,
    in_flight: HashMap<K, u64>,
    cache: HashMap<K, CacheEntry<I>>,
    failed: HashMap<K, String>,
    cached_bytes: usize,
}

impl<K: Eq + Hash + Clone, I> State<K, I> {
    fn remove(&mut self, key: &K) {
        if let Some(entry) = self.cache.remove(key) {
            self.cached_bytes -= entry.bytes;
        }
        self.failed.remove(key);
    }

    fn trim(&mut self) {
        while self.cached_bytes > self.budget_bytes && self.cache.len() > self.keep_min {
            let victim = self
                .cache
                .iter()
                .filter(|(key, _)| self.target.as_ref() != Some(*key))
                .max_by_key(|(key, entry)| {
                    let rank = self.desired.iter().position(|k| k == *key);
                    (
                        rank.unwrap_or(usize::MAX),
                        std::cmp::Reverse(entry.last_used),
                    )
                })
                .map(|(key, _)| key.clone());
            let Some(key) = victim else { break };
            self.remove(&key);
        }
    }
}

type Shared<K, I> = Arc<(Mutex<State<K, I>>, Condvar)>;

pub struct ImageLoader<K = usize, I = RgbaImage> {
    shared: Shared<K, I>,
}

impl ImageLoader {
    /// Notify is a hint to look up the key again, never a delivery of pixel data.
    pub fn new(
        budget_mb: usize,
        read: impl Fn(usize) -> Result<Vec<u8>, String> + Send + Sync + 'static,
        notify: impl Fn(usize) + Send + Sync + 'static,
    ) -> Self {
        Self::with_mapper(budget_mb, read, notify, std::convert::identity)
    }
}

impl<I: Send + Sync + 'static> ImageLoader<usize, I> {
    /// Keep only the mapped buffer (one RGBA8 image) in the cache.
    pub fn with_mapper(
        budget_mb: usize,
        read: impl Fn(usize) -> Result<Vec<u8>, String> + Send + Sync + 'static,
        notify: impl Fn(usize) + Send + Sync + 'static,
        map: impl Fn(RgbaImage) -> I + Send + Sync + 'static,
    ) -> Self {
        Self::start(
            budget_mb,
            0,
            move |key| {
                let raw = read(*key)?;
                let rgba = decode_still(&raw, |_| None)?;
                let size = rgba.as_raw().len();
                drop(raw);
                Ok((map(rgba), size))
            },
            move |key, _| notify(*key),
        )
    }

    pub fn cached(&self, id: usize) -> bool {
        self.shared.0.lock().unwrap().cache.contains_key(&id)
    }
}

impl<K: Eq + Hash + Clone + Send + 'static, I: Send + Sync + 'static> ImageLoader<K, I> {
    fn start(
        budget_mb: usize,
        keep_min: usize,
        decode: impl Fn(&K) -> Result<(I, usize), String> + Send + Sync + 'static,
        notify: impl Fn(&K, bool) + Send + Sync + 'static,
    ) -> Self {
        let loader = Self {
            shared: Arc::new((
                Mutex::new(State {
                    shutdown: false,
                    tick: 0,
                    budget_bytes: budget_mb.saturating_mul(MIB),
                    keep_min,
                    target: None,
                    desired: Vec::new(),
                    pending: VecDeque::new(),
                    in_flight: HashMap::new(),
                    cache: HashMap::new(),
                    failed: HashMap::new(),
                    cached_bytes: 0,
                }),
                Condvar::new(),
            )),
        };
        let callbacks = Arc::new((decode, notify));
        for index in 0..2 {
            let shared = loader.shared.clone();
            let callbacks = callbacks.clone();
            thread::Builder::new()
                .name(format!("lite-decode-{index}"))
                .spawn(move || worker(&shared, &callbacks.0, &callbacks.1))
                .expect("cannot start image decoder");
        }
        loader
    }

    /// Replace queued work. Evicting a prefetched entry never requeues it.
    pub fn request(&self, target: Option<K>, prefetch: &[K]) {
        let (lock, ready) = &*self.shared;
        let mut st = lock.lock().unwrap();
        st.desired = target.iter().cloned().collect();
        st.target = target;
        // An oversized image is protected only while it remains the target.
        st.trim();
        for key in prefetch {
            if !st.desired.contains(key) {
                st.desired.push(key.clone());
            }
        }
        st.pending = st
            .desired
            .iter()
            .filter(|key| {
                !st.cache.contains_key(*key)
                    && !st.failed.contains_key(*key)
                    && !st.in_flight.contains_key(*key)
            })
            .cloned()
            .collect();
        ready.notify_all();
    }

    pub fn lookup(&self, key: impl Borrow<K>) -> ImageLookup<I> {
        let mut st = self.shared.0.lock().unwrap();
        st.tick += 1;
        let tick = st.tick;
        if let Some(entry) = st.cache.get_mut(key.borrow()) {
            entry.last_used = tick;
            return ImageLookup::Ready(entry.image.clone());
        }
        if let Some(err) = st.failed.get(key.borrow()) {
            return ImageLookup::Error(err.clone());
        }
        ImageLookup::Loading
    }

    pub fn evict(&self, key: impl Borrow<K>) {
        let mut st = self.shared.0.lock().unwrap();
        let key = key.borrow();
        st.pending.retain(|k| k != key);
        st.in_flight.remove(key);
        st.remove(key);
    }

    /// Invalidate even running jobs. A subsequent request for the same key gets a new ticket.
    pub fn clear(&self) {
        let mut st = self.shared.0.lock().unwrap();
        st.target = None;
        st.desired.clear();
        st.pending.clear();
        st.in_flight.clear();
        st.cache.clear();
        st.failed.clear();
        st.cached_bytes = 0;
    }
}

impl<K, I> Drop for ImageLoader<K, I> {
    fn drop(&mut self) {
        let (lock, ready) = &*self.shared;
        let mut st = lock.lock().unwrap();
        st.shutdown = true;
        st.cache.clear();
        ready.notify_all();
    }
}

fn worker<K: Eq + Hash + Clone, I>(
    shared: &Shared<K, I>,
    decode: impl Fn(&K) -> Result<(I, usize), String>,
    notify: impl Fn(&K, bool),
) {
    let (lock, ready) = &**shared;
    loop {
        let mut st = lock.lock().unwrap();
        while st.pending.is_empty() && !st.shutdown {
            st = ready.wait(st).unwrap();
        }
        if st.shutdown {
            return;
        }
        let key = st.pending.pop_front().unwrap();
        st.tick += 1;
        let ticket = st.tick;
        st.in_flight.insert(key.clone(), ticket);
        drop(st);

        let result = decode(&key);
        let mut st = lock.lock().unwrap();
        if st.shutdown || st.in_flight.get(&key) != Some(&ticket) {
            continue;
        }
        st.in_flight.remove(&key);
        if !st.desired.contains(&key) {
            continue;
        }
        let current = st.target.as_ref() == Some(&key);
        match result {
            Ok((image, bytes)) => {
                st.tick += 1;
                let last_used = st.tick;
                st.cache.insert(
                    key.clone(),
                    CacheEntry {
                        image: Arc::new(image),
                        last_used,
                        bytes,
                    },
                );
                st.cached_bytes += bytes;
                st.trim();
                if !st.cache.contains_key(&key) {
                    continue;
                }
            }
            Err(err) => {
                st.failed.insert(key.clone(), err);
            }
        }
        drop(st);
        notify(&key, current);
    }
}

type TiffFallback = fn(&[u8]) -> Option<(DynamicImage, Option<Orientation>)>;

fn decode_still(raw: &[u8], fallback: TiffFallback) -> Result<RgbaImage, String> {
    let reader = ImageReader::new(Cursor::new(raw))
        .with_guessed_format()
        .map_err(|e| format!("포맷 감지 실패: {e}"))?;
    let is_tiff = reader.format() == Some(image::ImageFormat::Tiff);
    let (mut image, orientation) = match reader.into_decoder() {
        Ok(mut decoder) => {
            let (w, h) = decoder.dimensions();
            if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_FRAME as u64 / 4 {
                return Err("이미지 크기 제한 초과".into());
            }
            // from_decoder bypasses ImageReader::decode's output reservation.
            image::Limits::default()
                .reserve(decoder.total_bytes())
                .map_err(|e| e.to_string())?;
            let orientation = decoder.orientation().ok();
            let image = DynamicImage::from_decoder(decoder)
                .map_err(|e| format!("이미지 디코딩 실패: {e}"))?;
            (image, orientation)
        }
        Err(err) => is_tiff
            .then(|| fallback(raw))
            .flatten()
            .ok_or_else(|| format!("디코더 초기화 실패: {err}"))?,
    };
    if let Some(orient) = orientation {
        image.apply_orientation(orient);
    }
    Ok(image.into_rgba8())
}
