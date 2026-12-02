use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use rusqlite::{params, OptionalExtension};
use serde::Deserialize;

use super::{error::LibraryError, models::VideoPreparationProgress, Library};

const MAX_SCRUB_FRAMES: u64 = 240;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VideoProbe {
    pub(crate) container: String,
    pub(crate) video_codec: String,
    pub(crate) audio_codec: Option<String>,
    pub(crate) duration_ms: u64,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

#[derive(Deserialize)]
struct ProbeOutput {
    streams: Vec<ProbeStream>,
    format: ProbeFormat,
}

#[derive(Deserialize)]
struct ProbeStream {
    codec_type: String,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

#[derive(Deserialize)]
struct ProbeFormat {
    format_name: String,
    duration: String,
}

pub(crate) trait VideoTool {
    fn probe(&self, source: &Path, extension: &str) -> Result<VideoProbe, LibraryError>;
    fn create_poster(
        &self,
        source: &Path,
        seek_ms: u64,
        destination: &Path,
    ) -> Result<(), LibraryError>;
    fn create_scrub_frames(
        &self,
        source: &Path,
        timestamps_ms: &[u64],
        destination: &Path,
    ) -> Result<(), LibraryError>;
    fn create_proxy(&self, source: &Path, destination: &Path) -> Result<(), LibraryError>;
}

struct PendingVideo {
    asset_id: String,
    relative_path: String,
    duration_ms: u64,
    container: String,
    video_codec: String,
    audio_codec: Option<String>,
}

struct ProcessVideoTool<'a> {
    cancel: &'a AtomicBool,
}

static NEVER_CANCEL: AtomicBool = AtomicBool::new(false);

impl ProcessVideoTool<'_> {
    fn uncancelled() -> Self {
        Self {
            cancel: &NEVER_CANCEL,
        }
    }

    fn run<const N: usize>(
        &self,
        name: &str,
        arguments: [OsString; N],
    ) -> Result<Vec<u8>, LibraryError> {
        run_tool_with_cancel(name, arguments, self.cancel)
    }
}

pub(crate) fn probe_video(source: &Path, extension: &str) -> Result<VideoProbe, LibraryError> {
    ProcessVideoTool::uncancelled().probe(source, extension)
}

fn ffmpeg_seek_seconds(seek_ms: u64) -> String {
    format!("{}.{:03}", seek_ms / 1_000, seek_ms % 1_000)
}

pub(crate) fn render_video_frame_webp(
    source: &Path,
    seek_ms: u64,
) -> Result<Vec<u8>, LibraryError> {
    let seek = ffmpeg_seek_seconds(seek_ms);
    run_tool(
        "ffmpeg",
        [
            "-v".into(),
            "error".into(),
            "-ss".into(),
            seek.into(),
            "-i".into(),
            source.as_os_str().to_owned(),
            "-frames:v".into(),
            "1".into(),
            "-vf".into(),
            "scale=640:640:force_original_aspect_ratio=decrease".into(),
            "-c:v".into(),
            "libwebp".into(),
            "-f".into(),
            "image2pipe".into(),
            "-".into(),
        ],
    )
}

/// Fast keyframe-seek JPEG thumbnail for external Archive videos: avoids `ffprobe` and slow
/// single-threaded `libwebp` encoding so dense video folders fill in rapidly.
pub(crate) fn render_video_frame_jpeg(
    source: &Path,
    seek_ms: u64,
) -> Result<Vec<u8>, LibraryError> {
    let seek = ffmpeg_seek_seconds(seek_ms);
    run_tool(
        "ffmpeg",
        [
            "-v".into(),
            "error".into(),
            "-noaccurate_seek".into(),
            "-ss".into(),
            seek.into(),
            "-i".into(),
            source.as_os_str().to_owned(),
            "-frames:v".into(),
            "1".into(),
            "-vf".into(),
            "scale=400:400:force_original_aspect_ratio=decrease".into(),
            "-c:v".into(),
            "mjpeg".into(),
            "-q:v".into(),
            "5".into(),
            "-f".into(),
            "image2pipe".into(),
            "-".into(),
        ],
    )
}

/// Prefix of a user-chosen video thumbnail inside `video-media/<asset id>/`. It lives next to
/// `poster.webp` (kept, so interrupted-preparation checks and re-preparation still work) and
/// inside the directory trash purge removes. Each choice gets a new file name, because the
/// thumbnail revision the WebView caches by is derived from the path.
const CUSTOM_THUMBNAIL_PREFIX: &str = "custom-";

impl Library {
    /// Makes the frame at `time_ms` of a prepared video its thumbnail (local only; the cloud
    /// copy keeps the previous thumbnail).
    pub fn set_video_thumbnail_from_frame(
        &self,
        asset_id: &str,
        time_ms: u64,
    ) -> Result<super::models::AssetSummary, LibraryError> {
        self.set_video_thumbnail_with(asset_id, |source| render_video_frame_webp(source, time_ms))?;
        self.get_asset(asset_id)
    }

    /// Vault variant: ffmpeg reads the frame from an in-memory decrypting loopback stream that
    /// `with_stream(item_id, work)` serves while `work(url)` runs, so no plaintext file is
    /// written (ADR-0039).
    pub fn set_encrypted_vault_thumbnail_from_frame(
        &self,
        item_id: &str,
        time_ms: u64,
        with_stream: impl FnOnce(&str, &mut dyn FnMut(&str)),
    ) -> Result<(), LibraryError> {
        let mut frame = Err(LibraryError::VideoPreparationFailed);
        with_stream(item_id, &mut |url| {
            frame = render_video_frame_webp(Path::new(url), time_ms);
        });
        self.set_encrypted_vault_thumbnail(item_id, &frame?)
    }

    /// Fills in vault video lengths a few at a time: FFprobe reads each video through a
    /// decrypting loopback stream (see `set_encrypted_vault_thumbnail_from_frame`).
    pub fn fill_encrypted_vault_video_durations(
        &self,
        with_stream: impl Fn(&str, &mut dyn FnMut(&str)),
    ) -> Result<super::models::EncryptedVaultDurationFill, LibraryError> {
        const BATCH: usize = 8;
        self.fill_encrypted_vault_video_durations_with(BATCH, |item_id, file_name| {
            let extension = Path::new(file_name)
                .extension()
                .and_then(|value| value.to_str())
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            let mut duration = None;
            with_stream(item_id, &mut |url| {
                duration = probe_video(Path::new(url), &extension)
                    .ok()
                    .map(|probe| probe.duration_ms);
            });
            duration
        })
    }

    /// `render` turns the original video file into WebP bytes. Returns the new thumbnail path.
    pub(crate) fn set_video_thumbnail_with(
        &self,
        asset_id: &str,
        render: impl FnOnce(&Path) -> Result<Vec<u8>, LibraryError>,
    ) -> Result<String, LibraryError> {
        let _guard = self
            .video_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (relative_path, previous, state): (String, Option<String>, String) = self
            .connection()?
            .query_row(
                "SELECT assets.relative_path, assets.thumbnail_relative_path,
                        video_assets.preparation_state
                 FROM assets JOIN video_assets ON video_assets.asset_id = assets.id
                 WHERE assets.id = ?1 AND assets.status != 'trash'",
                [asset_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?
            .ok_or(LibraryError::AssetNotFound)?;
        if state != "ready" {
            return Err(LibraryError::VideoPreparationFailed);
        }
        let bytes = render(&self.root().join(&relative_path))?;
        if bytes.is_empty() || image::load_from_memory(&bytes).is_err() {
            return Err(LibraryError::VideoPreparationFailed);
        }
        let digest = ring::digest::digest(&ring::digest::SHA256, &bytes);
        let short_hash = digest.as_ref()[..8]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let directory_relative = format!("video-media/{asset_id}");
        let file_name = format!("{CUSTOM_THUMBNAIL_PREFIX}{short_hash}.webp");
        let new_relative = format!("{directory_relative}/{file_name}");
        if previous.as_deref() == Some(new_relative.as_str()) {
            return Ok(new_relative);
        }
        let directory = self.root().join(&directory_relative);
        fs::create_dir_all(&directory).map_err(|source| LibraryError::WriteAsset {
            path: directory.clone(),
            source,
        })?;
        let temporary = directory.join(format!(
            ".{CUSTOM_THUMBNAIL_PREFIX}{}.tmp",
            uuid::Uuid::new_v4()
        ));
        let destination = directory.join(&file_name);
        fs::write(&temporary, &bytes)
            .and_then(|()| fs::rename(&temporary, &destination))
            .map_err(|source| {
                let _ = fs::remove_file(&temporary);
                LibraryError::WriteAsset {
                    path: destination.clone(),
                    source,
                }
            })?;
        if let Err(error) = self.connection().and_then(|connection| {
            connection
                .execute(
                    "UPDATE assets SET thumbnail_relative_path = ?2 WHERE id = ?1",
                    params![asset_id, new_relative],
                )
                .map_err(Into::into)
        }) {
            let _ = fs::remove_file(&destination);
            return Err(error);
        }
        let custom_prefix = format!("{directory_relative}/{CUSTOM_THUMBNAIL_PREFIX}");
        if let Some(previous) = previous.filter(|path| path.starts_with(&custom_prefix)) {
            let _ = fs::remove_file(self.root().join(previous));
        }
        Ok(new_relative)
    }
}

impl VideoTool for ProcessVideoTool<'_> {
    fn probe(&self, source: &Path, extension: &str) -> Result<VideoProbe, LibraryError> {
        let output = self.run(
            "ffprobe",
            [
                "-v".into(),
                "error".into(),
                "-show_streams".into(),
                "-show_format".into(),
                "-of".into(),
                "json".into(),
                source.as_os_str().to_owned(),
            ],
        )?;
        let stdout = String::from_utf8(output).map_err(|_| LibraryError::VideoPreparationFailed)?;
        parse_probe(&stdout, extension)
    }

    fn create_poster(
        &self,
        source: &Path,
        seek_ms: u64,
        destination: &Path,
    ) -> Result<(), LibraryError> {
        let seek_seconds = ffmpeg_seek_seconds(seek_ms);
        self.run(
            "ffmpeg",
            [
                "-y".into(),
                "-v".into(),
                "error".into(),
                "-ss".into(),
                seek_seconds.into(),
                "-i".into(),
                source.as_os_str().to_owned(),
                "-frames:v".into(),
                "1".into(),
                "-vf".into(),
                "scale=640:640:force_original_aspect_ratio=decrease".into(),
                destination.as_os_str().to_owned(),
            ],
        )?;
        Ok(())
    }

    fn create_scrub_frames(
        &self,
        source: &Path,
        timestamps_ms: &[u64],
        destination: &Path,
    ) -> Result<(), LibraryError> {
        let first = timestamps_ms
            .first()
            .copied()
            .ok_or(LibraryError::VideoPreparationFailed)?;
        let count =
            u64::try_from(timestamps_ms.len()).map_err(|_| LibraryError::VideoPreparationFailed)?;
        let duration_ms = first
            .checked_mul(2)
            .and_then(|interval| interval.checked_mul(count))
            .ok_or(LibraryError::VideoPreparationFailed)?;
        fs::create_dir(destination).map_err(|_| LibraryError::VideoPreparationFailed)?;
        let output_pattern = destination.join("%03d.webp");
        self.run(
            "ffmpeg",
            [
                "-y".into(),
                "-v".into(),
                "error".into(),
                "-i".into(),
                source.as_os_str().to_owned(),
                "-vf".into(),
                format!(
                    "fps={count}000/{duration_ms},scale=640:640:force_original_aspect_ratio=decrease"
                )
                .into(),
                "-frames:v".into(),
                count.to_string().into(),
                "-c:v".into(),
                "libwebp".into(),
                "-start_number".into(),
                "0".into(),
                output_pattern.as_os_str().to_owned(),
            ],
        )?;
        Ok(())
    }

    fn create_proxy(&self, source: &Path, destination: &Path) -> Result<(), LibraryError> {
        self.run(
            "ffmpeg",
            [
                "-y".into(),
                "-v".into(),
                "error".into(),
                "-i".into(),
                source.as_os_str().to_owned(),
                "-vf".into(),
                "scale=w='min(1920,iw)':h='min(1080,ih)':force_original_aspect_ratio=decrease:force_divisible_by=2,fps=30".into(),
                "-c:v".into(),
                if cfg!(windows) { "h264_mf" } else { "libx264" }.into(),
                "-pix_fmt".into(),
                if cfg!(windows) { "nv12" } else { "yuv420p" }.into(),
                "-c:a".into(),
                "aac".into(),
                "-movflags".into(),
                "+faststart".into(),
                destination.as_os_str().to_owned(),
            ],
        )?;
        Ok(())
    }
}

impl Library {
    pub(crate) fn stop_video_preparation(&self) {
        self.video_preparation_stop.store(true, Ordering::Relaxed);
    }

    pub(crate) fn reset_video_preparation_stop(&self) {
        self.video_preparation_stop.store(false, Ordering::Relaxed);
    }

    pub fn prepare_pending_videos(
        &self,
        limit: u32,
    ) -> Result<VideoPreparationProgress, LibraryError> {
        crate::auto_jobs::tracked(
            self,
            "videos",
            || {
                self.prepare_pending_videos_with(
                    &ProcessVideoTool {
                        cancel: &self.video_preparation_stop,
                    },
                    limit,
                )
            },
            |result| (result.failed == 0, Some(result.processed as u64)),
        )
    }

    pub(crate) fn prepare_pending_videos_with<T: VideoTool>(
        &self,
        tool: &T,
        limit: u32,
    ) -> Result<VideoPreparationProgress, LibraryError> {
        let mut progress = VideoPreparationProgress {
            processed: 0,
            remaining: 0,
            failed: 0,
            changed_asset_ids: Vec::new(),
        };
        for _ in 0..limit.clamp(1, 10) {
            let _guard = self
                .video_lock
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if self.video_preparation_stop.load(Ordering::Relaxed) {
                break;
            }
            if crate::workload::is_restricted() && !crate::auto_jobs::manual(self, "videos") {
                break;
            }
            let Some(video) = self.reserve_pending_video(None)? else {
                break;
            };
            let asset_id = video.asset_id.clone();
            if self
                .prepare_video(tool, video, &self.video_preparation_stop)
                .is_err()
            {
                if self.video_preparation_stop.load(Ordering::Relaxed) {
                    self.remove_video_derivatives(&asset_id)?;
                    self.connection()?.execute(
                        "UPDATE video_assets SET preparation_state = 'pending', preparation_error = NULL WHERE asset_id = ?1",
                        [&asset_id],
                    )?;
                    break;
                }
                self.mark_video_failed(&asset_id)?;
                progress.failed += 1;
            } else if let Err(error) = self.requeue_cloud_asset_after_thumbnail_ready(&asset_id) {
                eprintln!("cloud thumbnail-wait requeue failed for {asset_id}: {error}");
            }
            progress.processed += 1;
            progress.changed_asset_ids.push(asset_id);
        }
        progress.remaining = u32::try_from(self.connection()?.query_row(
            "SELECT COUNT(*) FROM video_assets
             JOIN assets ON assets.id = video_assets.asset_id
             WHERE video_assets.preparation_state = 'pending' AND assets.status = 'normal'",
            [],
            |row| row.get::<_, i64>(0),
        )?)
        .map_err(|_| rusqlite::Error::InvalidQuery)?;
        Ok(progress)
    }

    pub fn retry_video_preparation(&self, asset_id: &str) -> Result<(), LibraryError> {
        let changed = self.connection()?.execute(
            "UPDATE video_assets
             SET preparation_state = 'pending', preparation_error = NULL
             WHERE asset_id = ?1 AND preparation_state = 'failed'
               AND EXISTS (
                 SELECT 1 FROM assets
                 WHERE assets.id = video_assets.asset_id AND assets.status = 'normal'
               )",
            [asset_id],
        )?;
        if changed == 0 {
            return Err(LibraryError::AssetNotFound);
        }
        // A light-mode upload owns preparation, so an explicit retry must wake
        // that owner before the ordinary preparation loop resumes.
        self.requeue_cloud_asset_after_thumbnail_ready(asset_id)?;
        Ok(())
    }

    pub(crate) fn requeue_interrupted_video_preparation(&self) -> Result<(), LibraryError> {
        let connection = self.connection()?;
        let candidates = connection
            .prepare(
                "SELECT asset_id, preparation_state, playback_kind, scrub_frame_count
                 FROM video_assets
                 WHERE preparation_state IN ('processing', 'ready')",
            )?
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(connection);

        for (asset_id, state, playback_kind, scrub_frame_count) in candidates {
            let interrupted = state == "processing";
            let incomplete = state == "ready"
                && !self.video_derivatives_complete(
                    &asset_id,
                    playback_kind.as_deref(),
                    scrub_frame_count,
                );
            if !interrupted && !incomplete {
                continue;
            }
            self.remove_video_derivatives(&asset_id)?;
            let mut connection = self.connection()?;
            let transaction = connection.transaction()?;
            transaction.execute(
                "UPDATE assets SET thumbnail_relative_path = NULL WHERE id = ?1",
                [&asset_id],
            )?;
            transaction.execute(
                "UPDATE video_assets
                 SET preparation_state = 'pending', preparation_error = NULL,
                     playback_kind = NULL, poster_relative_path = NULL,
                     scrub_relative_dir = NULL, scrub_frame_count = 0,
                     proxy_relative_path = NULL
                 WHERE asset_id = ?1",
                [&asset_id],
            )?;
            transaction.commit()?;
        }
        Ok(())
    }

    fn video_derivatives_complete(
        &self,
        asset_id: &str,
        playback_kind: Option<&str>,
        scrub_frame_count: i64,
    ) -> bool {
        let Ok(scrub_frame_count) = u64::try_from(scrub_frame_count) else {
            return false;
        };
        if !safe_asset_id(asset_id) || !(1..=MAX_SCRUB_FRAMES).contains(&scrub_frame_count) {
            return false;
        }
        let directory = self.root().join("video-media").join(asset_id);
        if require_non_empty_file(&directory.join("poster.webp")).is_err()
            || !scrub_frames_complete(&directory.join("scrub"), scrub_frame_count)
        {
            return false;
        }
        match playback_kind {
            Some("original") => true,
            Some("proxy") => require_non_empty_file(&directory.join("playback.mp4")).is_ok(),
            _ => false,
        }
    }

    fn remove_video_derivatives(&self, asset_id: &str) -> Result<(), LibraryError> {
        if !safe_asset_id(asset_id) {
            return Err(LibraryError::UnsafeMediaPath);
        }
        let directory = self.root().join("video-media").join(asset_id);
        let metadata = match fs::symlink_metadata(&directory) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(_) => return Err(LibraryError::UnsafeMediaPath),
        };
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(LibraryError::UnsafeMediaPath);
        }
        let canonical_root =
            fs::canonicalize(self.root()).map_err(|_| LibraryError::UnsafeMediaPath)?;
        let canonical_directory =
            fs::canonicalize(&directory).map_err(|_| LibraryError::UnsafeMediaPath)?;
        if canonical_directory == canonical_root
            || !canonical_directory.starts_with(&canonical_root)
        {
            return Err(LibraryError::UnsafeMediaPath);
        }
        fs::remove_dir_all(canonical_directory).map_err(|_| LibraryError::VideoPreparationFailed)
    }

    /// Only the video already claimed by the upload worker is eligible here.
    pub(crate) fn prepare_upload_video(&self, asset_id: &str) -> Result<(), LibraryError> {
        self.prepare_upload_video_with(asset_id, &ProcessVideoTool::uncancelled())
    }

    fn prepare_upload_video_with<T: VideoTool>(
        &self,
        asset_id: &str,
        tool: &T,
    ) -> Result<(), LibraryError> {
        let _guard = self
            .video_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let thumbnail: Option<String> = self.connection()?.query_row(
            "SELECT thumbnail_relative_path FROM assets WHERE id=?1",
            [asset_id],
            |row| row.get(0),
        )?;
        if thumbnail
            .as_deref()
            .is_some_and(|path| self.open_library_media(path).is_ok())
        {
            return Ok(());
        }
        if let Some(video) = self.reserve_pending_video(Some(asset_id))? {
            if let Err(error) = self.prepare_video(tool, video, &NEVER_CANCEL) {
                self.mark_video_failed(asset_id)?;
                return Err(error);
            }
            crate::workload::video_prepared();
        }
        Ok(())
    }

    fn reserve_pending_video(
        &self,
        only_asset: Option<&str>,
    ) -> Result<Option<PendingVideo>, LibraryError> {
        self.connection()?
            .query_row(
                "UPDATE video_assets
                 SET preparation_state = 'processing'
                 WHERE asset_id = (
                    SELECT video_assets.asset_id FROM video_assets
                    JOIN assets ON assets.id = video_assets.asset_id
                    WHERE video_assets.preparation_state = 'pending'
                      AND (?1 IS NULL OR assets.id = ?1)
                      AND assets.status = 'normal'
                    ORDER BY assets.collected_at DESC, video_assets.asset_id LIMIT 1
                 )
                 RETURNING asset_id, duration_ms, container, video_codec, audio_codec,
                    (SELECT relative_path FROM assets WHERE assets.id = video_assets.asset_id)",
                [only_asset],
                |row| {
                    Ok(PendingVideo {
                        asset_id: row.get(0)?,
                        duration_ms: u64::try_from(row.get::<_, i64>(1)?)
                            .map_err(|_| rusqlite::Error::InvalidQuery)?,
                        container: row.get(2)?,
                        video_codec: row.get(3)?,
                        audio_codec: row.get(4)?,
                        relative_path: row.get(5)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    fn prepare_video<T: VideoTool>(
        &self,
        tool: &T,
        video: PendingVideo,
        cancel: &AtomicBool,
    ) -> Result<(), LibraryError> {
        let mut activity = crate::activities::Job::start(
            format!("preview:{}", video.asset_id),
            "preparation",
            "미리보기 준비",
            None,
        );
        let result = (|| {
            if !safe_asset_id(&video.asset_id) {
                return Err(LibraryError::VideoPreparationFailed);
            }
            let source = self.root().join(&video.relative_path);
            if !source.is_file() {
                return Err(LibraryError::VideoPreparationFailed);
            }
            let pending = self
                .root()
                .join("video-media")
                .join(format!(".pending-{}", uuid::Uuid::new_v4()));
            fs::create_dir(&pending).map_err(|_| LibraryError::VideoPreparationFailed)?;
            let prepared = (|| {
                let check_cancel = || {
                    if cancel.load(Ordering::Relaxed) {
                        Err(LibraryError::VideoPreparationFailed)
                    } else {
                        Ok(())
                    }
                };
                check_cancel()?;
                let poster = pending.join("poster.webp");
                tool.create_poster(&source, poster_seek_ms(video.duration_ms), &poster)?;
                check_cancel()?;
                let timestamps = scrub_timestamps_ms(video.duration_ms);
                let scrub = pending.join("scrub");
                tool.create_scrub_frames(&source, &timestamps, &scrub)?;
                check_cancel()?;
                let playback_kind = if direct_playback(
                    &video.container,
                    &video.video_codec,
                    video.audio_codec.as_deref(),
                ) {
                    "original"
                } else {
                    tool.create_proxy(&source, &pending.join("playback.mp4"))?;
                    "proxy"
                };
                require_non_empty_file(&poster)?;
                for index in 0..timestamps.len() {
                    require_non_empty_file(&scrub.join(format!("{index:03}.webp")))?;
                }
                if playback_kind == "proxy" {
                    require_non_empty_file(&pending.join("playback.mp4"))?;
                }
                check_cancel()?;
                Ok::<_, LibraryError>((playback_kind, timestamps.len()))
            })();
            let (playback_kind, scrub_frame_count) = match prepared {
                Ok(prepared) => prepared,
                Err(error) => {
                    let _ = fs::remove_dir_all(&pending);
                    return Err(error);
                }
            };
            let final_directory = self.root().join("video-media").join(&video.asset_id);
            if final_directory.exists() {
                let _ = fs::remove_dir_all(&pending);
                return Err(LibraryError::VideoPreparationFailed);
            }
            install_prepared_directory(&pending, &final_directory)?;
            let poster_relative_path = format!("video-media/{}/poster.webp", video.asset_id);
            let scrub_relative_dir = format!("video-media/{}/scrub", video.asset_id);
            let proxy_relative_path = (playback_kind == "proxy")
                .then(|| format!("video-media/{}/playback.mp4", video.asset_id));
            let mut connection = self.connection()?;
            let transaction = connection.transaction()?;
            transaction.execute(
                "UPDATE assets SET thumbnail_relative_path = ?2 WHERE id = ?1",
                params![video.asset_id, poster_relative_path],
            )?;
            transaction.execute(
                "UPDATE video_assets
             SET preparation_state = 'ready', preparation_error = NULL,
                 playback_kind = ?2, poster_relative_path = ?3, scrub_relative_dir = ?4,
                 scrub_frame_count = ?5, proxy_relative_path = ?6
             WHERE asset_id = ?1",
                params![
                    video.asset_id,
                    playback_kind,
                    poster_relative_path,
                    scrub_relative_dir,
                    i64::try_from(scrub_frame_count).map_err(|_| rusqlite::Error::InvalidQuery)?,
                    proxy_relative_path
                ],
            )?;
            transaction.commit()?;
            Ok(())
        })();
        activity.complete(&result);
        result
    }

    fn mark_video_failed(&self, asset_id: &str) -> Result<(), LibraryError> {
        self.connection()?.execute(
            "UPDATE video_assets
             SET preparation_state = 'failed', preparation_error = 'video_preparation_failed'
             WHERE asset_id = ?1",
            [asset_id],
        )?;
        Ok(())
    }
}

fn install_prepared_directory(pending: &Path, final_directory: &Path) -> Result<(), LibraryError> {
    if fs::rename(pending, final_directory).is_ok() {
        return Ok(());
    }
    let _ = fs::remove_dir_all(pending);
    Err(LibraryError::VideoPreparationFailed)
}

fn safe_asset_id(asset_id: &str) -> bool {
    !asset_id.is_empty()
        && asset_id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

fn run_tool<const N: usize>(name: &str, arguments: [OsString; N]) -> Result<Vec<u8>, LibraryError> {
    run_tool_with_cancel(name, arguments, &NEVER_CANCEL)
}

fn run_tool_with_cancel<const N: usize>(
    name: &str,
    arguments: [OsString; N],
    cancel: &AtomicBool,
) -> Result<Vec<u8>, LibraryError> {
    run_similarity_tool(
        name,
        &arguments,
        cancel,
        std::time::Instant::now() + std::time::Duration::from_secs(30 * 60),
        None,
    )
    .map_err(|error| {
        if error == "tool_unavailable" {
            LibraryError::VideoToolUnavailable
        } else {
            LibraryError::VideoPreparationFailed
        }
    })
}

#[cfg(windows)]
fn tool_path(name: &str) -> Option<PathBuf> {
    let executable_name = format!("{name}.exe");
    let current_executable = std::env::current_exe().ok();
    let bundled = current_executable
        .as_deref()
        .and_then(Path::parent)
        .map(|directory| directory.join(&executable_name));
    let test_bundle = current_executable
        .as_deref()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(|directory| directory.join(&executable_name));
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("binaries")
        .join(format!("{name}-x86_64-pc-windows-msvc.exe"));
    [bundled, test_bundle, Some(source)]
        .into_iter()
        .flatten()
        .find(|path| path.is_file())
}

#[cfg(target_os = "linux")]
fn tool_path(name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    if !matches!(name, "ffmpeg" | "ffprobe") {
        return None;
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|directory| directory.is_absolute())
        .map(|directory| directory.join(name))
        .find(|path| {
            path.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

/// Fingerprint jobs share the installed tools, but never create playback derivatives.
pub(crate) fn similarity_tool_profile() -> Result<String, &'static str> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let path = tool_path("ffmpeg").ok_or("tool_unavailable")?;
    let mut file = fs::File::open(path).map_err(|_| "tool_unavailable")?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|_| "tool_unavailable")?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

pub(crate) fn inspect_similarity_geometry(
    source: &Path,
    cancel: &std::sync::atomic::AtomicBool,
    deadline: std::time::Instant,
) -> Result<(), &'static str> {
    let output = run_similarity_tool(
        "ffprobe",
        &[
            "-v".into(),
            "error".into(),
            "-select_streams".into(),
            "v:0".into(),
            "-show_streams".into(),
            "-of".into(),
            "json".into(),
            source.as_os_str().to_owned(),
        ],
        cancel,
        deadline,
        None,
    )?;
    let json: serde_json::Value = serde_json::from_slice(&output).map_err(|_| "decode_failed")?;
    let stream = json["streams"]
        .as_array()
        .and_then(|s| s.first())
        .ok_or("decode_failed")?;
    let width = stream["width"].as_u64().ok_or("unsupported_geometry")?;
    let height = stream["height"].as_u64().ok_or("unsupported_geometry")?;
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err("unsupported_geometry");
    }
    if stream["sample_aspect_ratio"]
        .as_str()
        .is_some_and(|sar| !matches!(sar, "1:1" | "N/A"))
    {
        return Err("unsupported_geometry");
    }
    if stream["tags"]["rotate"]
        .as_str()
        .is_some_and(|r| r.parse::<i64>().map_or(true, |n| n % 360 != 0))
        || stream["side_data_list"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|r| r["rotation"].as_f64().is_some_and(|n| n % 360.0 != 0.0))
        })
    {
        return Err("unsupported_geometry");
    }
    Ok(())
}

pub(crate) fn extract_similarity_frame(
    source: &Path,
    at_ms: u64,
    cancel: &std::sync::atomic::AtomicBool,
    deadline: std::time::Instant,
) -> Result<image::DynamicImage, &'static str> {
    let temporary = tempfile::Builder::new()
        .prefix("lakomics-video-similarity-")
        .suffix(".png")
        .tempfile()
        .map_err(|_| "decode_failed")?;
    let seek = format!("{}.{:03}", at_ms / 1000, at_ms % 1000);
    run_similarity_tool(
        "ffmpeg",
        &[
            "-y".into(),
            "-nostdin".into(),
            "-hide_banner".into(),
            "-v".into(),
            "error".into(),
            "-threads".into(),
            "1".into(),
            "-ss".into(),
            seek.into(),
            "-i".into(),
            source.as_os_str().to_owned(),
            "-map".into(),
            "0:v:0".into(),
            "-an".into(),
            "-sn".into(),
            "-dn".into(),
            "-frames:v".into(),
            "1".into(),
            "-vf".into(),
            "scale=512:512:force_original_aspect_ratio=decrease".into(),
            "-c:v".into(),
            "png".into(),
            "-threads".into(),
            "1".into(),
            temporary.path().as_os_str().to_owned(),
        ],
        cancel,
        deadline,
        Some(temporary.path()),
    )?;
    let frame = image::open(temporary.path()).map_err(|_| "decode_failed")?;
    if frame.width() > 512 || frame.height() > 512 {
        return Err("decode_failed");
    }
    Ok(frame)
}

fn run_similarity_tool(
    name: &str,
    arguments: &[OsString],
    cancel: &std::sync::atomic::AtomicBool,
    deadline: std::time::Instant,
    output_file: Option<&Path>,
) -> Result<Vec<u8>, &'static str> {
    use std::{
        io::Read,
        process::Stdio,
        sync::atomic::{AtomicBool, Ordering},
        time::{Duration, Instant},
    };
    struct ReapedChild(std::process::Child);
    impl Drop for ReapedChild {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    fn drain(mut reader: impl Read, cap: usize, overflow: &AtomicBool) -> Vec<u8> {
        let mut retained = Vec::new();
        let mut chunk = [0_u8; 8192];
        loop {
            let Ok(n) = reader.read(&mut chunk) else {
                break;
            };
            if n == 0 {
                break;
            }
            let take = n.min(cap.saturating_sub(retained.len()));
            retained.extend_from_slice(&chunk[..take]);
            if take < n {
                overflow.store(true, Ordering::Relaxed);
            }
        }
        retained
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled");
    }
    if Instant::now() >= deadline {
        return Err("timeout");
    }
    let mut command = Command::new(tool_path(name).ok_or("tool_unavailable")?);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x08000000 | 0x00004000); // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS
    let mut child = ReapedChild(command.spawn().map_err(|_| "tool_unavailable")?);
    // Kernel ownership also terminates this child if the application exits before
    // its cancellation worker can run. Ordinary completion still kill/waits below.
    #[cfg(windows)]
    let _job = SimilarityProcessJob::assign(&child.0)?;
    let stdout = child.0.stdout.take().ok_or("decode_failed")?;
    let stderr = child.0.stderr.take().ok_or("decode_failed")?;
    let overflow = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let out = scope.spawn(|| drain(stdout, 1024 * 1024, &overflow));
        // Continue draining even after the diagnostic retention limit is reached.
        let err = scope.spawn(|| drain(stderr, 16 * 1024, &AtomicBool::new(false)));
        let outcome = loop {
            if cancel.load(Ordering::Relaxed) {
                break Err("cancelled");
            }
            if Instant::now() >= deadline {
                break Err("timeout");
            }
            if overflow.load(Ordering::Relaxed)
                || output_file
                    .is_some_and(|p| fs::metadata(p).is_ok_and(|m| m.len() > 2 * 1024 * 1024))
            {
                break Err("output_limit");
            }
            match child.0.try_wait() {
                Ok(Some(status)) => {
                    break if status.success() {
                        Ok(())
                    } else {
                        Err("decode_failed")
                    }
                }
                Err(_) => break Err("decode_failed"),
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        // Always terminate/reap before joining pipe readers, including cancellation.
        let _ = child.0.kill();
        let _ = child.0.wait();
        let bytes = out.join().map_err(|_| "decode_failed")?;
        let _ = err.join();
        outcome?;
        if overflow.load(Ordering::Relaxed) {
            return Err("output_limit");
        }
        if let Some(path) = output_file {
            let size = fs::metadata(path)
                .map_err(|_| "insufficient_evidence")?
                .len();
            if size == 0 {
                return Err("insufficient_evidence");
            }
            if size > 2 * 1024 * 1024 {
                return Err("output_limit");
            }
        }
        Ok(bytes)
    })
}

#[cfg(windows)]
struct SimilarityProcessJob(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl SimilarityProcessJob {
    fn assign(child: &std::process::Child) -> Result<Self, &'static str> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::*;
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return Err("process_limit_failed");
        }
        let job = Self(handle);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_PROCESS_MEMORY;
        limits.ProcessMemoryLimit = 1024 * 1024 * 1024;
        let configured = unsafe {
            SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of_val(&limits) as u32,
            )
        };
        if configured == 0
            || unsafe { AssignProcessToJobObject(handle, child.as_raw_handle()) } == 0
        {
            return Err("process_limit_failed");
        }
        Ok(job)
    }
}

#[cfg(windows)]
impl Drop for SimilarityProcessJob {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

fn scrub_frames_complete(directory: &Path, expected_count: u64) -> bool {
    let Ok(expected_count) = usize::try_from(expected_count) else {
        return false;
    };
    let Ok(entries) = fs::read_dir(directory) else {
        return false;
    };
    let mut found = vec![false; expected_count];
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            return false;
        };
        if !file_type.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(stem) = name.strip_suffix(".webp") else {
            continue;
        };
        if stem.len() != 3 || !stem.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        let Ok(index) = stem.parse::<usize>() else {
            continue;
        };
        if let Some(slot) = found.get_mut(index) {
            *slot = true;
        }
    }
    found.into_iter().all(|present| present)
}

fn require_non_empty_file(path: &Path) -> Result<(), LibraryError> {
    if path
        .metadata()
        .is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
    {
        Ok(())
    } else {
        Err(LibraryError::VideoPreparationFailed)
    }
}

fn direct_playback(container: &str, video_codec: &str, audio_codec: Option<&str>) -> bool {
    match (container, video_codec) {
        ("mp4" | "mov", "h264") => matches!(audio_codec, None | Some("aac" | "mp3")),
        ("webm", "vp8" | "vp9" | "av1") => {
            matches!(audio_codec, None | Some("opus" | "vorbis"))
        }
        _ => false,
    }
}

fn poster_seek_ms(duration_ms: u64) -> u64 {
    duration_ms.min(1_000) / 2
}

fn scrub_timestamps_ms(duration_ms: u64) -> Vec<u64> {
    let count = duration_ms.div_ceil(1_000).clamp(1, MAX_SCRUB_FRAMES);
    (0..count)
        .map(|index| ((index * 2 + 1) * duration_ms) / (count * 2))
        .collect()
}

pub(crate) fn parse_probe(json: &str, extension: &str) -> Result<VideoProbe, LibraryError> {
    let output: ProbeOutput =
        serde_json::from_str(json).map_err(|_| LibraryError::UnsupportedVideo)?;
    let extension = extension.to_ascii_lowercase();
    let formats = output.format.format_name.split(',').collect::<Vec<_>>();
    let container = if formats.contains(&"mov") {
        if extension == "mov" {
            "mov"
        } else {
            "mp4"
        }
    } else if formats.contains(&"webm") {
        "webm"
    } else {
        return Err(LibraryError::UnsupportedVideo);
    }
    .to_owned();
    let video = output
        .streams
        .iter()
        .find(|stream| stream.codec_type == "video")
        .ok_or(LibraryError::UnsupportedVideo)?;
    let video_codec = video
        .codec_name
        .clone()
        .ok_or(LibraryError::UnsupportedVideo)?;
    let width = video
        .width
        .filter(|value| *value > 0)
        .ok_or(LibraryError::UnsupportedVideo)?;
    let height = video
        .height
        .filter(|value| *value > 0)
        .ok_or(LibraryError::UnsupportedVideo)?;
    let duration_seconds = output
        .format
        .duration
        .parse::<f64>()
        .map_err(|_| LibraryError::UnsupportedVideo)?;
    if !duration_seconds.is_finite() || duration_seconds <= 0.0 {
        return Err(LibraryError::UnsupportedVideo);
    }
    let audio_codec = output
        .streams
        .iter()
        .find(|stream| stream.codec_type == "audio")
        .and_then(|stream| stream.codec_name.clone());
    Ok(VideoProbe {
        container,
        video_codec,
        audio_codec,
        duration_ms: (duration_seconds * 1_000.0).round() as u64,
        width,
        height,
    })
}

#[test]
#[ignore = "explicit native FFmpeg lifecycle acceptance"]
fn native_similarity_tool_timeout_and_cancellation() {
    use std::{
        sync::atomic::{AtomicBool, Ordering},
        time::{Duration, Instant},
    };
    let arguments: Vec<OsString> = [
        "-nostdin",
        "-v",
        "error",
        "-re",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=64x64:rate=10:duration=30",
        "-f",
        "null",
        "-",
    ]
    .into_iter()
    .map(Into::into)
    .collect();
    let started = Instant::now();
    assert_eq!(
        run_similarity_tool(
            "ffmpeg",
            &arguments,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_millis(150),
            None
        ),
        Err("timeout")
    );
    assert!(started.elapsed() < Duration::from_secs(2));
    let cancel = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(150));
            cancel.store(true, Ordering::Relaxed);
        });
        assert_eq!(
            run_similarity_tool(
                "ffmpeg",
                &arguments,
                &cancel,
                Instant::now() + Duration::from_secs(30),
                None
            ),
            Err("cancelled")
        );
    });
    assert!(started.elapsed() < Duration::from_secs(4));
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::Path,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use rusqlite::params;

    use super::{
        direct_playback, ffmpeg_seek_seconds, install_prepared_directory, parse_probe,
        poster_seek_ms, scrub_timestamps_ms, VideoProbe, VideoTool,
    };
    use crate::library::{error::LibraryError, models::MediaSummary, Library};

    #[derive(Default)]
    struct FakeVideoTool {
        proxy_calls: AtomicUsize,
        poster_seeks_ms: std::cell::RefCell<Vec<u64>>,
    }

    struct FailingVideoTool;

    impl VideoTool for FakeVideoTool {
        fn probe(&self, _source: &Path, extension: &str) -> Result<VideoProbe, LibraryError> {
            Ok(VideoProbe {
                container: extension.to_owned(),
                video_codec: "h264".into(),
                audio_codec: Some("aac".into()),
                duration_ms: 2_000,
                width: 1920,
                height: 1080,
            })
        }

        fn create_poster(
            &self,
            _source: &Path,
            seek_ms: u64,
            destination: &Path,
        ) -> Result<(), LibraryError> {
            self.poster_seeks_ms.borrow_mut().push(seek_ms);
            fs::write(destination, b"poster").map_err(|_| LibraryError::VideoPreparationFailed)
        }

        fn create_scrub_frames(
            &self,
            _source: &Path,
            timestamps_ms: &[u64],
            destination: &Path,
        ) -> Result<(), LibraryError> {
            fs::create_dir(destination).map_err(|_| LibraryError::VideoPreparationFailed)?;
            for (index, timestamp) in timestamps_ms.iter().enumerate() {
                fs::write(
                    destination.join(format!("{index:03}.webp")),
                    timestamp.to_string(),
                )
                .map_err(|_| LibraryError::VideoPreparationFailed)?;
            }
            Ok(())
        }

        fn create_proxy(&self, _source: &Path, destination: &Path) -> Result<(), LibraryError> {
            self.proxy_calls.fetch_add(1, Ordering::SeqCst);
            fs::write(destination, b"proxy").map_err(|_| LibraryError::VideoPreparationFailed)
        }
    }

    impl VideoTool for FailingVideoTool {
        fn probe(&self, _source: &Path, _extension: &str) -> Result<VideoProbe, LibraryError> {
            Err(LibraryError::VideoPreparationFailed)
        }

        fn create_poster(
            &self,
            _source: &Path,
            _seek_ms: u64,
            _destination: &Path,
        ) -> Result<(), LibraryError> {
            Err(LibraryError::VideoPreparationFailed)
        }

        fn create_scrub_frames(
            &self,
            _source: &Path,
            _timestamps_ms: &[u64],
            _destination: &Path,
        ) -> Result<(), LibraryError> {
            unreachable!()
        }

        fn create_proxy(&self, _source: &Path, _destination: &Path) -> Result<(), LibraryError> {
            unreachable!()
        }
    }

    #[test]
    fn webm_vp9_opus_and_mp4_h264_aac_use_original_playback() {
        assert!(direct_playback("webm", "vp9", Some("opus")));
        assert!(direct_playback("mp4", "h264", Some("aac")));
        assert!(direct_playback("mov", "h264", None));
    }

    #[test]
    fn prores_hevc_and_incompatible_audio_use_proxy_playback() {
        assert!(!direct_playback("mov", "prores", Some("pcm_s16le")));
        assert!(!direct_playback("mp4", "hevc", Some("aac")));
        assert!(!direct_playback("webm", "vp9", Some("aac")));
    }

    #[test]
    fn scrub_plan_uses_one_frame_per_second_up_to_two_hundred_forty() {
        let short = scrub_timestamps_ms(20_000);
        assert_eq!(short.len(), 20);
        assert_eq!(short.first(), Some(&500));
        assert_eq!(short.last(), Some(&19_500));

        let long = scrub_timestamps_ms(3_600_000);
        assert_eq!(long.len(), 240);
        assert_eq!(long.first(), Some(&7_500));
        assert_eq!(long.last(), Some(&3_592_500));
    }

    #[test]
    fn ffprobe_json_is_normalized_to_video_metadata() {
        let json = r#"{
            "streams": [
                {"codec_type":"video","codec_name":"vp9","width":1920,"height":1080},
                {"codec_type":"audio","codec_name":"opus"}
            ],
            "format": {"format_name":"matroska,webm","duration":"65.432"}
        }"#;

        let probe = parse_probe(json, "webm").unwrap();

        assert_eq!(probe.container, "webm");
        assert_eq!(probe.video_codec, "vp9");
        assert_eq!(probe.audio_codec.as_deref(), Some("opus"));
        assert_eq!(probe.duration_ms, 65_432);
        assert_eq!((probe.width, probe.height), (1920, 1080));
    }

    #[test]
    fn ffprobe_json_uses_detected_container_when_extension_is_misleading() {
        let json = r#"{
            "streams": [
                {"codec_type":"video","codec_name":"av1","width":1920,"height":1080},
                {"codec_type":"audio","codec_name":"aac"}
            ],
            "format": {"format_name":"matroska,webm","duration":"1952.517"}
        }"#;

        let probe = parse_probe(json, "mp4").unwrap();

        assert_eq!(probe.container, "webm");
        assert_eq!(probe.video_codec, "av1");
        assert_eq!(probe.audio_codec.as_deref(), Some("aac"));
        assert_eq!(probe.duration_ms, 1_952_517);
    }

    #[test]
    fn ffprobe_json_rejects_missing_video_or_invalid_duration() {
        let audio_only = r#"{
            "streams": [{"codec_type":"audio","codec_name":"aac"}],
            "format": {"format_name":"mov,mp4","duration":"10.0"}
        }"#;
        let zero_duration = r#"{
            "streams": [{"codec_type":"video","codec_name":"h264","width":10,"height":10}],
            "format": {"format_name":"mov,mp4","duration":"0"}
        }"#;

        assert!(parse_probe(audio_only, "mp4").is_err());
        assert!(parse_probe(zero_duration, "mp4").is_err());
        assert!(parse_probe(zero_duration, "mkv").is_err());
    }

    #[test]
    fn stopped_preparation_requeues_and_removes_partial_derivatives() {
        struct StopDuringPoster<'a>(&'a Library);
        impl VideoTool for StopDuringPoster<'_> {
            fn probe(&self, _: &Path, _: &str) -> Result<VideoProbe, LibraryError> {
                unreachable!()
            }
            fn create_poster(
                &self,
                _: &Path,
                _: u64,
                destination: &Path,
            ) -> Result<(), LibraryError> {
                assert!(self.0.video_lock.try_lock().is_err());
                fs::write(destination, b"partial").unwrap();
                self.0.stop_video_preparation();
                Ok(())
            }
            fn create_scrub_frames(
                &self,
                _: &Path,
                _: &[u64],
                _: &Path,
            ) -> Result<(), LibraryError> {
                unreachable!()
            }
            fn create_proxy(&self, _: &Path, _: &Path) -> Result<(), LibraryError> {
                unreachable!()
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_pending_video(&library, "video-1", "mp4", "h264", Some("aac"), 2_000);
        insert_pending_video(&library, "video-2", "mp4", "h264", Some("aac"), 2_000);
        let progress = library
            .prepare_pending_videos_with(&StopDuringPoster(&library), 10)
            .unwrap();
        assert_eq!(
            (progress.processed, progress.remaining, progress.failed),
            (0, 2, 0)
        );
        assert!(progress.changed_asset_ids.is_empty());
        assert_eq!(
            fs::read_dir(library.root().join("video-media"))
                .unwrap()
                .count(),
            0
        );
        let states: Vec<String> = library
            .connection()
            .unwrap()
            .prepare("SELECT preparation_state FROM video_assets ORDER BY asset_id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(states, ["pending", "pending"]);
        let automatic = crate::auto_jobs::Run::begin(&library, "videos").unwrap();
        let still_stopped = library
            .prepare_pending_videos_with(&FakeVideoTool::default(), 10)
            .unwrap();
        assert_eq!((still_stopped.processed, still_stopped.remaining), (0, 2));
        drop(automatic);
        library.reset_video_preparation_stop();
        let resumed = library
            .prepare_pending_videos_with(&FakeVideoTool::default(), 10)
            .unwrap();
        assert_eq!(
            (resumed.processed, resumed.remaining, resumed.failed),
            (2, 0, 0)
        );
    }

    #[test]
    fn preparation_picks_newest_import_then_asset_id() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        for id in ["a-old", "b-new", "c-new"] {
            insert_pending_video(&library, id, "mp4", "h264", Some("aac"), 2_000);
        }
        library.connection().unwrap().execute(
            "UPDATE assets SET collected_at = '2026-11-10T00:00:00Z' WHERE id IN ('b-new', 'c-new')", [],
        ).unwrap();
        let tool = FakeVideoTool::default();
        for id in ["b-new", "c-new", "a-old"] {
            assert_eq!(
                library
                    .prepare_pending_videos_with(&tool, 1)
                    .unwrap()
                    .changed_asset_ids,
                [id]
            );
        }
    }

    #[test]
    fn pending_video_preparation_counts_and_picks_only_normal_assets() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        for id in ["a-trashed", "normal-1", "normal-2"] {
            insert_pending_video(&library, id, "mp4", "h264", Some("aac"), 2_000);
        }
        library
            .connection()
            .unwrap()
            .execute(
                "UPDATE assets SET status = 'trash' WHERE id = 'a-trashed'",
                [],
            )
            .unwrap();
        let tool = FakeVideoTool::default();

        let first = library.prepare_pending_videos_with(&tool, 1).unwrap();
        assert_eq!((first.processed, first.remaining, first.failed), (1, 1, 0));
        assert_eq!(first.changed_asset_ids, vec!["normal-1"]);
        let second = library.prepare_pending_videos_with(&tool, 1).unwrap();
        assert_eq!(
            (second.processed, second.remaining, second.failed),
            (1, 0, 0)
        );
        assert_eq!(second.changed_asset_ids, vec!["normal-2"]);
        let idle = library.prepare_pending_videos_with(&tool, 1).unwrap();
        assert_eq!((idle.processed, idle.remaining, idle.failed), (0, 0, 0));
        assert!(idle.changed_asset_ids.is_empty());
        let trashed_state: String = library
            .connection()
            .unwrap()
            .query_row(
                "SELECT preparation_state FROM video_assets WHERE asset_id = 'a-trashed'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(trashed_state, "pending");
        assert!(!library.root().join("video-media/a-trashed").exists());
    }

    #[test]
    fn preparation_installs_complete_outputs_before_marking_ready() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_pending_video(&library, "video-1", "mp4", "h264", Some("aac"), 2_000);
        library.seed_cloud_backfill_queue().unwrap();
        library
            .connection()
            .unwrap()
            .execute(
                "UPDATE cloud_sync_queue SET status = 'failed', last_error = ?2
                 WHERE entity_type = 'asset' AND entity_id = ?1 AND operation = 'upsert'",
                params![
                    "video-1",
                    LibraryError::CloudThumbnailUnavailable.to_string()
                ],
            )
            .unwrap();
        let tool = FakeVideoTool::default();

        let progress = library.prepare_pending_videos_with(&tool, 1).unwrap();

        assert_eq!(progress.processed, 1);
        assert_eq!(progress.remaining, 0);
        assert_eq!(progress.failed, 0);
        assert_eq!(progress.changed_asset_ids, vec!["video-1"]);
        assert_eq!(tool.proxy_calls.load(Ordering::SeqCst), 0);
        let asset = library.get_asset("video-1").unwrap();
        assert!(matches!(
            asset.media,
            MediaSummary::Video {
                preparation_state: crate::library::models::VideoPreparationState::Ready,
                scrub_frame_count: 2,
                ..
            }
        ));
        assert_eq!(
            asset.thumbnail_relative_path.as_deref(),
            Some("video-media/video-1/poster.webp")
        );
        let cloud_queue: (String, Option<String>) = library
            .connection()
            .unwrap()
            .query_row(
                "SELECT status, last_error FROM cloud_sync_queue
                 WHERE entity_type = 'asset' AND entity_id = 'video-1' AND operation = 'upsert'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(cloud_queue, ("pending".into(), None));
        assert!(library
            .root()
            .join("video-media/video-1/poster.webp")
            .is_file());
        assert!(library
            .root()
            .join("video-media/video-1/scrub/000.webp")
            .is_file());
        assert!(library
            .root()
            .join("video-media/video-1/scrub/001.webp")
            .is_file());
        assert!(!library
            .root()
            .join("video-media/video-1/playback.mp4")
            .exists());
    }

    #[test]
    fn failed_derivative_install_removes_the_pending_directory() {
        let temp = tempfile::tempdir().unwrap();
        let pending = temp.path().join(".pending-test");
        let destination = temp.path().join("video-1");
        fs::create_dir(&pending).unwrap();
        fs::write(pending.join("poster.webp"), b"poster").unwrap();
        fs::create_dir(&destination).unwrap();
        fs::write(destination.join("existing"), b"keep").unwrap();

        let result = install_prepared_directory(&pending, &destination);

        assert!(matches!(result, Err(LibraryError::VideoPreparationFailed)));
        assert!(!pending.exists());
        assert!(destination.join("existing").is_file());
    }

    #[test]
    fn incompatible_video_creates_a_proxy_before_marking_ready() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_pending_video(
            &library,
            "video-1",
            "mov",
            "prores",
            Some("pcm_s16le"),
            1_000,
        );
        let tool = FakeVideoTool::default();

        let progress = library.prepare_pending_videos_with(&tool, 1).unwrap();

        assert_eq!(progress.failed, 0);
        assert_eq!(tool.proxy_calls.load(Ordering::SeqCst), 1);
        assert!(library
            .root()
            .join("video-media/video-1/playback.mp4")
            .is_file());
        let playback_kind: String = library
            .connection()
            .unwrap()
            .query_row(
                "SELECT playback_kind FROM video_assets WHERE asset_id = 'video-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(playback_kind, "proxy");
    }

    #[test]
    fn workload_upload_prepares_only_requested_video_and_reuses_existing_thumbnail() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        for id in ["video-1", "video-2", "video-3"] {
            insert_pending_video(&library, id, "mp4", "h264", Some("aac"), 1_000);
        }
        let tool = FakeVideoTool::default();
        library.prepare_upload_video_with("video-2", &tool).unwrap();
        assert_eq!(tool.poster_seeks_ms.borrow().len(), 1);
        let state = |id: &str| {
            library
                .connection()
                .unwrap()
                .query_row(
                    "SELECT preparation_state FROM video_assets WHERE asset_id=?1",
                    [id],
                    |r| r.get::<_, String>(0),
                )
                .unwrap()
        };
        assert_eq!(state("video-2"), "ready");
        assert_eq!(state("video-1"), "pending");
        assert_eq!(state("video-3"), "pending");
        // A usable poster is sufficient even if other preparation remains pending.
        library
            .connection()
            .unwrap()
            .execute(
                "UPDATE video_assets SET preparation_state='pending' WHERE asset_id='video-2'",
                [],
            )
            .unwrap();
        library
            .prepare_upload_video_with("video-2", &FailingVideoTool)
            .unwrap();
        assert_eq!(state("video-2"), "pending");
        library
            .prepare_upload_video_with("video-3", &FailingVideoTool)
            .unwrap_err();
        assert_eq!(state("video-3"), "failed");
        assert_eq!(state("video-1"), "pending");
    }

    #[test]
    fn workload_video_retry_wakes_only_thumbnail_waiting_uploads() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_pending_video(&library, "video-1", "mp4", "h264", Some("aac"), 1_000);
        library
            .prepare_pending_videos_with(&FailingVideoTool, 1)
            .unwrap();
        library.connection().unwrap().execute("INSERT INTO cloud_sync_queue(id,entity_type,entity_id,operation,status,revision,updated_at,last_error) VALUES('upload','asset','video-1','upsert','failed',1,'2026',?1)", [LibraryError::CloudThumbnailUnavailable.to_string()]).unwrap();
        library.retry_video_preparation("video-1").unwrap();
        let status: String = library
            .connection()
            .unwrap()
            .query_row(
                "SELECT status FROM cloud_sync_queue WHERE id='upload'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(status, "pending");
        library
            .prepare_pending_videos_with(&FailingVideoTool, 1)
            .unwrap();
        library.connection().unwrap().execute("UPDATE cloud_sync_queue SET status='failed',last_error='unrelated permanent error' WHERE id='upload'", []).unwrap();
        library.retry_video_preparation("video-1").unwrap();
        let status: String = library
            .connection()
            .unwrap()
            .query_row(
                "SELECT status FROM cloud_sync_queue WHERE id='upload'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(status, "failed");
    }

    #[test]
    fn failed_video_waits_for_explicit_retry() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_pending_video(&library, "video-1", "mp4", "h264", Some("aac"), 1_000);

        let failed = library
            .prepare_pending_videos_with(&FailingVideoTool, 1)
            .unwrap();
        let repeated = library
            .prepare_pending_videos_with(&FailingVideoTool, 1)
            .unwrap();

        assert_eq!((failed.processed, failed.failed), (1, 1));
        assert_eq!((repeated.processed, repeated.remaining), (0, 0));
        library.retry_video_preparation("video-1").unwrap();
        let recovered = library
            .prepare_pending_videos_with(&FakeVideoTool::default(), 1)
            .unwrap();
        assert_eq!((recovered.processed, recovered.failed), (1, 0));
    }

    #[test]
    fn complete_ready_video_stays_ready_when_library_opens() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_pending_video(&library, "video-1", "mp4", "h264", Some("aac"), 2_000);
        library
            .prepare_pending_videos_with(&FakeVideoTool::default(), 1)
            .unwrap();
        drop(library);

        let reopened = Library::open(temp.path()).unwrap();
        let state: String = reopened
            .connection()
            .unwrap()
            .query_row(
                "SELECT preparation_state FROM video_assets WHERE asset_id = 'video-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();

        assert_eq!(state, "ready");
        assert!(reopened
            .root()
            .join("video-media/video-1/scrub/001.webp")
            .is_file());
    }

    #[test]
    fn ready_video_with_missing_scrub_frame_is_requeued_when_library_opens() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_pending_video(&library, "video-1", "mp4", "h264", Some("aac"), 2_000);
        library
            .prepare_pending_videos_with(&FakeVideoTool::default(), 1)
            .unwrap();
        fs::remove_file(library.root().join("video-media/video-1/scrub/001.webp")).unwrap();
        drop(library);

        let reopened = Library::open(temp.path()).unwrap();
        let (state, thumbnail): (String, Option<String>) = reopened
            .connection()
            .unwrap()
            .query_row(
                "SELECT video.preparation_state, asset.thumbnail_relative_path
                 FROM video_assets AS video JOIN assets AS asset ON asset.id = video.asset_id
                 WHERE video.asset_id = 'video-1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();

        assert_eq!(state, "pending");
        assert_eq!(thumbnail, None);
        assert!(!reopened.root().join("video-media/video-1").exists());
    }

    #[test]
    fn interrupted_processing_is_requeued_when_library_opens() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_pending_video(&library, "video-1", "mp4", "h264", Some("aac"), 1_000);
        library
            .connection()
            .unwrap()
            .execute(
                "UPDATE video_assets SET preparation_state = 'processing' WHERE asset_id = 'video-1'",
                [],
            )
            .unwrap();
        drop(library);

        let reopened = Library::open(temp.path()).unwrap();
        let state: String = reopened
            .connection()
            .unwrap()
            .query_row(
                "SELECT preparation_state FROM video_assets WHERE asset_id = 'video-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();

        assert_eq!(state, "pending");
    }

    #[test]
    fn ffmpeg_seek_seconds_preserves_whole_seconds_and_milliseconds() {
        assert_eq!(ffmpeg_seek_seconds(250), "0.250");
        assert_eq!(ffmpeg_seek_seconds(10_000), "10.000");
        assert_eq!(ffmpeg_seek_seconds(174_195), "174.195");
        assert_eq!(ffmpeg_seek_seconds(1_952_517), "1952.517");
    }

    #[test]
    fn poster_seek_stays_at_half_second_for_normal_videos() {
        assert_eq!(poster_seek_ms(1_000), 500);
        assert_eq!(poster_seek_ms(65_432), 500);
        assert_eq!(poster_seek_ms(25_263), 500);
    }

    #[test]
    fn poster_seek_stays_inside_ultra_short_clips() {
        assert_eq!(poster_seek_ms(200), 100);
        assert_eq!(poster_seek_ms(400), 200);
        assert_eq!(poster_seek_ms(520), 260);
        for duration in [200, 400, 496, 520] {
            let seek = poster_seek_ms(duration);
            assert!(
                seek < duration,
                "seek {seek}ms must precede {duration}ms EOF",
            );
        }
    }

    #[test]
    fn poster_seek_never_underflows_on_zero_duration() {
        assert_eq!(poster_seek_ms(0), 0);
        assert_eq!(poster_seek_ms(1), 0);
    }

    #[test]
    fn preparation_requests_duration_based_poster_seek() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_pending_video(&library, "short-1", "mp4", "h264", Some("aac"), 200);
        let tool = FakeVideoTool::default();

        let progress = library.prepare_pending_videos_with(&tool, 1).unwrap();

        assert_eq!(progress.failed, 0);
        assert_eq!(tool.poster_seeks_ms.borrow().as_slice(), &[100]);
    }

    #[test]
    fn preparation_keeps_half_second_seek_for_normal_length_videos() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_pending_video(&library, "normal-1", "mp4", "h264", Some("aac"), 2_000);
        let tool = FakeVideoTool::default();

        let progress = library.prepare_pending_videos_with(&tool, 1).unwrap();

        assert_eq!(progress.failed, 0);
        assert_eq!(tool.poster_seeks_ms.borrow().as_slice(), &[500]);
    }

    fn webp(width: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::DynamicImage::new_rgb8(width, 4)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::WebP,
            )
            .unwrap();
        bytes
    }

    fn thumbnail_path(library: &Library, asset_id: &str) -> Option<String> {
        library
            .connection()
            .unwrap()
            .query_row(
                "SELECT thumbnail_relative_path FROM assets WHERE id = ?1",
                [asset_id],
                |row| row.get(0),
            )
            .unwrap()
    }

    #[test]
    fn a_chosen_frame_replaces_the_thumbnail_under_a_new_path_and_keeps_the_poster() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_pending_video(&library, "video-1", "mp4", "h264", Some("aac"), 2_000);
        let refused = library.set_video_thumbnail_with("video-1", |_| Ok(webp(8)));
        assert!(matches!(refused, Err(LibraryError::VideoPreparationFailed)));
        library
            .prepare_pending_videos_with(&FakeVideoTool::default(), 1)
            .unwrap();
        let poster = thumbnail_path(&library, "video-1").unwrap();

        let mut seen_source = None;
        let first = library
            .set_video_thumbnail_with("video-1", |source| {
                seen_source = Some(source.to_path_buf());
                Ok(webp(8))
            })
            .unwrap();
        assert_eq!(
            seen_source.unwrap(),
            library.root().join("assets/vi/video-1.mp4")
        );
        assert!(first.starts_with("video-media/video-1/custom-") && first.ends_with(".webp"));
        assert_eq!(
            thumbnail_path(&library, "video-1").as_deref(),
            Some(first.as_str())
        );
        assert!(library.root().join(&first).is_file());
        assert!(library.root().join(&poster).is_file());

        let second = library
            .set_video_thumbnail_with("video-1", |_| Ok(webp(9)))
            .unwrap();
        assert_ne!(first, second);
        assert!(!library.root().join(&first).exists());
        assert!(library.root().join(&second).is_file());
        assert_eq!(
            library
                .set_video_thumbnail_with("video-1", |_| Ok(webp(9)))
                .unwrap(),
            second
        );

        for bad in [Vec::new(), b"not an image".to_vec()] {
            assert!(matches!(
                library.set_video_thumbnail_with("video-1", |_| Ok(bad)),
                Err(LibraryError::VideoPreparationFailed)
            ));
        }
        assert_eq!(
            thumbnail_path(&library, "video-1").as_deref(),
            Some(second.as_str())
        );
        assert!(matches!(
            library.set_video_thumbnail_with("missing", |_| Ok(webp(8))),
            Err(LibraryError::AssetNotFound)
        ));
    }

    fn insert_pending_video(
        library: &Library,
        asset_id: &str,
        container: &str,
        video_codec: &str,
        audio_codec: Option<&str>,
        duration_ms: u64,
    ) {
        let source_relative_path = format!("assets/vi/{asset_id}.{container}");
        let source_path = library.root().join(&source_relative_path);
        fs::create_dir_all(source_path.parent().unwrap()).unwrap();
        fs::write(source_path, b"original").unwrap();
        let connection = library.connection().unwrap();
        connection
            .execute(
                "INSERT INTO assets (
                    id, content_hash, media_kind, original_name, relative_path,
                    thumbnail_relative_path, byte_size, width, height, collected_at
                 ) VALUES (?1, ?2, 'video', ?3, ?4, NULL, 8, 1920, 1080,
                    '2026-08-09T00:00:00Z')",
                params![
                    asset_id,
                    format!("hash-{asset_id}"),
                    asset_id,
                    source_relative_path
                ],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO video_assets (
                    asset_id, duration_ms, container, video_codec, audio_codec,
                    preparation_state, scrub_frame_count
                 ) VALUES (?1, ?2, ?3, ?4, ?5, 'pending', 0)",
                params![
                    asset_id,
                    i64::try_from(duration_ms).unwrap(),
                    container,
                    video_codec,
                    audio_codec
                ],
            )
            .unwrap();
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "requires installed system FFmpeg with libx264 and libwebp"]
fn linux_system_video_tools_create_and_probe_proxy() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source.mp4");
    run_tool(
        "ffmpeg",
        [
            "-v".into(),
            "error".into(),
            "-f".into(),
            "lavfi".into(),
            "-i".into(),
            "color=c=blue:s=64x64:d=1".into(),
            "-c:v".into(),
            "libx264".into(),
            source.as_os_str().to_owned(),
        ],
    )
    .unwrap();
    let proxy = temp.path().join("proxy.mp4");
    ProcessVideoTool::uncancelled()
        .create_proxy(&source, &proxy)
        .unwrap();
    let probe = ProcessVideoTool::uncancelled()
        .probe(&proxy, "mp4")
        .unwrap();
    assert_eq!(probe.video_codec, "h264");
    assert_eq!((probe.width, probe.height), (64, 64));
    assert!(probe.duration_ms > 0);
    let poster = temp.path().join("poster.webp");
    ProcessVideoTool::uncancelled()
        .create_poster(&proxy, 0, &poster)
        .unwrap();
    assert!(poster.metadata().unwrap().len() > 0);
    let frame = render_video_frame_webp(&proxy, 250).unwrap();
    let decoded = image::load_from_memory_with_format(&frame, image::ImageFormat::WebP).unwrap();
    assert!(decoded.width() > 0 && decoded.width() <= 640);
    assert!(decoded.height() > 0 && decoded.height() <= 640);
}
