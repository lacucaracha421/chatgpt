//! Disposable PC previews. Keep these out of the library, sync and backups.
use super::{works, Pixels, Work};
use std::{
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

#[derive(Clone)]
pub(crate) struct Cache {
    dir: PathBuf,
    root: PathBuf,
}

pub(super) struct Entry {
    path: PathBuf,
    stamp: u64,
}

fn hash(value: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

impl Cache {
    pub(crate) fn open(root: &Path) -> Option<Self> {
        let root = root.canonicalize().ok()?;
        #[cfg(windows)]
        let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        #[cfg(not(windows))]
        let base = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
        if !base.is_absolute() {
            return None;
        }
        let mut dir = base.canonicalize().ok()?;
        if dir.starts_with(&root) {
            return None;
        }
        for part in [
            "Lakomics",
            "CollectionPreviews",
            &format!("{:016x}", hash(&root)),
        ] {
            dir.push(part);
            if let Err(e) = fs::create_dir(&dir) {
                if e.kind() != io::ErrorKind::AlreadyExists {
                    return None;
                }
            }
            if dir.canonicalize().ok()? != dir {
                return None;
            }
        }
        Some(Self { dir, root })
    }

    pub(super) fn prepare(
        &self,
        work: &Work,
        cancel: &std::sync::atomic::AtomicBool,
        verify: bool,
    ) -> (usize, usize, usize) {
        if self.hero_entry(work).is_some_and(|e| e.open().is_none()) {
            self.hero(work);
        }
        if !matches!(work.kind.as_str(), "만화" | "게임" | "AV") {
            return (0, 0, 0);
        }
        let mut generated = 0;
        let mut ready = 0;
        let mut missing = 0;
        let count = if work.kind == "만화" {
            let edition = work.volumes.first().map_or(0, |v| v.edition);
            work.volumes
                .partition_point(|v| v.edition == edition)
                .max(1)
        } else {
            0
        };
        for volume in std::iter::once(None).chain((0..count).map(Some)) {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let Some(entry) = self.entry(work, volume) else {
                missing += 1;
                continue;
            };
            let current = || {
                if !verify {
                    entry.open().is_some()
                } else if volume.is_some() {
                    entry.read::<1>().is_some()
                } else {
                    entry.read::<4>().is_some()
                }
            };
            if current() {
                ready += 1;
                continue;
            }
            if let Some(i) = volume {
                super::bookcase::spine(Some(&self.root), work, i, Some(&entry), cancel);
            } else {
                super::render_frame(Some(&self.root), work, 0, true, false, cancel, Some(&entry));
            }
            if current() {
                generated += 1;
            } else {
                missing += 1;
            }
        }
        (generated, ready, missing)
    }

    fn hero_entry(&self, work: &Work) -> Option<Entry> {
        let slot = hash(("hero", &work.id));
        Some(Entry {
            path: self.dir.join(format!("{slot:016x}.rgba")),
            stamp: hash((1u32, slot, works::hero_stamp(work)?)),
        })
    }

    // A decoded backdrop takes milliseconds to read. The source is a photo of
    // several megabytes, too slow to decode while its page opens.
    pub(super) fn ready_hero(&self, work: &Work) -> Option<Pixels> {
        let [image] = self.hero_entry(work)?.read()?;
        Some(image)
    }

    pub(super) fn hero(&self, work: &Work) -> Option<Pixels> {
        self.ready_hero(work).or_else(|| {
            let image = super::hero(work)?;
            if let Some(entry) = self.hero_entry(work) {
                let _ = entry.write(&[&image]);
            }
            Some(image)
        })
    }

    // One slot per volume or modeled work. Replace obsolete versions in place.
    pub(super) fn entry(&self, work: &Work, volume: Option<usize>) -> Option<Entry> {
        let stamp = works::preview_stamp(&self.root, work, volume.unwrap_or(0))?;
        let slot = hash((&work.kind, &work.id, volume));
        Some(Entry {
            path: self.dir.join(format!("{slot:016x}.rgba")),
            // Bump the revision when changing a print, projection or pixel format.
            stamp: hash((2u32, slot, stamp)),
        })
    }
}

impl Entry {
    fn open(&self) -> Option<File> {
        let mut file = File::open(&self.path).ok()?;
        let mut stamp = [0; 8];
        file.read_exact(&mut stamp).ok()?;
        (u64::from_le_bytes(stamp) == self.stamp).then_some(file)
    }

    // The raw RGBA planes go straight to Slint. Validate before allocation
    // and treat interrupted writes and corrupt pixels as ordinary misses.
    pub(super) fn read<const N: usize>(&self) -> Option<[Pixels; N]> {
        let mut file = self.open()?;
        let mut result = Vec::with_capacity(N);
        for _ in 0..N {
            let mut header = [0; 16];
            file.read_exact(&mut header).ok()?;
            let w = u32::from_le_bytes(header[..4].try_into().ok()?);
            let h = u32::from_le_bytes(header[4..8].try_into().ok()?);
            if w == 0 || h == 0 || w > 2048 || h > 2048 || w * h > 2 * 1024 * 1024 {
                return None;
            }
            let mut plane = Pixels::new(w, h);
            file.read_exact(plane.make_mut_bytes()).ok()?;
            if hash((w, h, plane.as_bytes())).to_le_bytes() != header[8..] {
                return None;
            }
            result.push(plane);
        }
        result.try_into().ok()
    }

    pub(super) fn write(&self, planes: &[&Pixels]) -> io::Result<()> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let temp = self.path.with_extension(format!(
            "{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut options = File::options();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.write(true).create_new(true).open(&temp)?;
        let publish = || {
            file.write_all(&self.stamp.to_le_bytes())?;
            for p in planes {
                file.write_all(&p.width().to_le_bytes())?;
                file.write_all(&p.height().to_le_bytes())?;
                file.write_all(&hash((p.width(), p.height(), p.as_bytes())).to_le_bytes())?;
                file.write_all(p.as_bytes())?;
            }
            drop(file);
            fs::rename(&temp, &self.path)
        };
        let result = publish();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }
}

// The explicit preparation command can use more cores than the interactive
// background pass. Both use exactly the same catalog and display renderer.
pub(crate) fn prepare_all(root: &Path) -> Result<(), String> {
    use rayon::prelude::*;
    let items = super::read_catalog(Some(root), true)?;
    let cache = Cache::open(root).ok_or("Could not create the local preview directory")?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .map_err(|e| e.to_string())?;
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let mut missing = 0;
    for kind in ["게임", "만화", "AV"] {
        let (built, ready, skipped) = pool.install(|| {
            items
                .par_iter()
                .filter(|w| w.kind == kind)
                .map(|w| cache.prepare(w, &cancel, true))
                .reduce(|| (0, 0, 0), |(a, b, c), (d, e, f)| (a + d, b + e, c + f))
        });
        println!("{kind}: {built} generated, {ready} up to date, {skipped} unavailable");
        missing += skipped;
    }
    if missing > 0 {
        return Err(format!("{missing} unavailable previews"));
    }
    Ok(())
}
