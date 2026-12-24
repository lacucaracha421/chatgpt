//! Machine-local workload policy and native owners of mobile-critical timers.
use crate::library::authority_pass::LaneFailure;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

static LAUNCH_STARTED: OnceLock<Instant> = OnceLock::new();
const LAUNCH_FALLBACK: Duration = Duration::from_secs(12);

fn launch_ready(elapsed: Option<Duration>) -> bool {
    elapsed.is_none_or(|elapsed| elapsed >= LAUNCH_FALLBACK)
}

pub(crate) fn launch_maintenance_ready() -> bool {
    launch_ready(LAUNCH_STARTED.get().map(Instant::elapsed))
}

/// Heavy background computations (the tablet review-feed build, the S36 catch-up) start only
/// this long after launch, so the first screens' reads are not competing with them while the
/// library is still warming up. Counted from process start, so it also covers a renderer that
/// settles early; after it the usual cadence applies unchanged.
const STARTUP_BACKGROUND_GRACE: Duration = Duration::from_secs(20);

fn background_remaining(elapsed: Option<Duration>) -> Duration {
    elapsed.map_or(Duration::ZERO, |elapsed| {
        STARTUP_BACKGROUND_GRACE.saturating_sub(elapsed)
    })
}

/// True once the launch grace for heavy background computations has passed. Unit-test
/// libraries have no window/setup and never wait.
pub(crate) fn startup_background_ready() -> bool {
    startup_background_remaining().is_none()
}

/// Time left of the launch grace, or `None` when it has passed: an idle loop that skipped
/// heavy work because of it must wake no later than this.
pub(crate) fn startup_background_remaining() -> Option<Duration> {
    Some(background_remaining(LAUNCH_STARTED.get().map(Instant::elapsed)))
        .filter(|left| !left.is_zero())
}

/// Latest outcome of the background authority lanes for one library, in memory only.
/// A lane that fails every pass would otherwise be invisible; only closed codes are kept.
#[derive(Default)]
struct LaneHealth {
    root: Option<PathBuf>,
    authority: Option<LaneFailure>,
    assets: Option<LaneFailure>,
    asset_stopped: bool,
    authority_held: bool,
    asset_held: bool,
}
static LANE_HEALTH: Mutex<LaneHealth> = Mutex::new(LaneHealth {
    root: None,
    authority: None,
    assets: None,
    asset_stopped: false,
    authority_held: false,
    asset_held: false,
});

pub(crate) fn store_lane(
    root: &Path,
    assets: bool,
    failure: Option<&'static str>,
    stopped: bool,
    held: bool,
) -> bool {
    let mut guard = LANE_HEALTH
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let health = &mut *guard;
    if health.root.as_deref() != Some(root) {
        *health = LaneHealth {
            root: Some(root.to_path_buf()),
            ..LaneHealth::default()
        };
    }
    let visible = |h: &LaneHealth| {
        (
            h.authority.as_ref().map(|f| f.code),
            h.assets.as_ref().map(|f| f.code),
            h.asset_stopped,
            h.authority_held,
            h.asset_held,
        )
    };
    let before = visible(health);
    let slot = if assets {
        &mut health.assets
    } else {
        &mut health.authority
    };
    match failure {
        // Keep the time the failure began while the same cause repeats.
        Some(code) if slot.as_ref().is_some_and(|f| f.code == code) => {}
        Some(code) => {
            *slot = Some(LaneFailure {
                code,
                at: chrono::Utc::now().to_rfc3339(),
            })
        }
        None => *slot = None,
    }
    if assets {
        health.asset_stopped = stopped;
        health.asset_held = held;
    } else {
        health.authority_held = held;
    }
    before != visible(health)
}

/// Recorded failures, Asset stop, and the authority/Asset hold states for `root`.
pub(crate) fn lane_health(
    root: &Path,
) -> (Option<LaneFailure>, Option<LaneFailure>, bool, bool, bool) {
    let health = LANE_HEALTH
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if health.root.as_deref() != Some(root) {
        return (None, None, false, false, false);
    }
    (
        health.authority.clone(),
        health.assets.clone(),
        health.asset_stopped,
        health.authority_held,
        health.asset_held,
    )
}

const RECOVERY: Duration = Duration::from_secs(180);
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Settings {
    pub lightweight: bool,
    pub auto_enter_minutes: Option<u32>,
    pub close_to_tray: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            lightweight: false,
            auto_enter_minutes: None,
            close_to_tray: true,
        }
    }
}
#[derive(Default)]
struct Runtime {
    settings: Settings,
    path: Option<PathBuf>,
    recovery_until: Option<Instant>,
    inactive_since: Option<Instant>,
    /// 절약 모드 was switched on by inactivity, not by the user: it is never written to the
    /// machine settings, so the next app start is back in 일반 모드.
    auto_entered: bool,
    hidden: bool,
    tray_available: bool,
}
impl Runtime {
    fn restricted(&self, now: Instant) -> bool {
        self.settings.lightweight || self.recovery_until.is_some_and(|until| now < until)
    }
    fn set(&mut self, settings: Settings, now: Instant) {
        if self.settings.lightweight && !settings.lightweight {
            self.recovery_until = Some(now + RECOVERY);
        }
        if settings.lightweight {
            self.recovery_until = None;
        }
        // Turning the mode off manually grants a new inactivity period.
        if self.inactive_since.is_some() {
            self.inactive_since = Some(now);
        }
        self.settings = settings;
    }
    fn auto_due(&self, now: Instant) -> bool {
        !self.settings.lightweight
            && self
                .settings
                .auto_enter_minutes
                .zip(self.inactive_since)
                .is_some_and(|(minutes, since)| {
                    now.duration_since(since) >= Duration::from_secs(u64::from(minutes) * 60)
                })
    }
}
pub mod native;

fn runtime() -> &'static Mutex<Runtime> {
    static STATE: OnceLock<Mutex<Runtime>> = OnceLock::new();
    STATE.get_or_init(Mutex::default)
}
pub(crate) fn is_restricted() -> bool {
    runtime()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .restricted(Instant::now())
}
pub(crate) fn is_hidden() -> bool {
    runtime()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .hidden
}
pub(crate) fn is_lightweight() -> bool {
    runtime()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .settings
        .lightweight
}

/// What to write to the machine settings for a change, and whether 절약 모드 is then an
/// automatic one. The inactivity switch writes nothing; while an automatic 절약 모드 lasts,
/// saving other settings keeps the stored switch off.
fn saved_settings(
    settings: &Settings,
    was_auto: bool,
    automatic: bool,
) -> (Option<Settings>, bool) {
    let auto_entered = automatic || (was_auto && settings.lightweight);
    if automatic {
        return (None, auto_entered);
    }
    let mut saved = settings.clone();
    if auto_entered {
        saved.lightweight = false;
    }
    (Some(saved), auto_entered)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_background_work_waits_for_the_launch_grace() {
        assert_eq!(background_remaining(None), Duration::ZERO);
        assert_eq!(
            background_remaining(Some(Duration::ZERO)),
            STARTUP_BACKGROUND_GRACE
        );
        assert_eq!(
            background_remaining(Some(STARTUP_BACKGROUND_GRACE - Duration::from_secs(5))),
            Duration::from_secs(5)
        );
        assert_eq!(
            background_remaining(Some(STARTUP_BACKGROUND_GRACE)),
            Duration::ZERO
        );
        assert_eq!(
            background_remaining(Some(STARTUP_BACKGROUND_GRACE * 3)),
            Duration::ZERO
        );
        // No window/setup (unit tests, tools): never waits.
        assert!(startup_background_ready());
    }

    #[test]
    fn workload_defaults_and_recovery_are_machine_local() {
        let now = Instant::now();
        let mut state = Runtime::default();
        assert!(state.settings.close_to_tray);
        assert!(!state.auto_due(now));
        state.set(
            Settings {
                lightweight: true,
                ..Settings::default()
            },
            now,
        );
        assert!(state.restricted(now + RECOVERY));
        state.set(Settings::default(), now);
        assert!(state.restricted(now + Duration::from_secs(179)));
        assert!(!state.restricted(now + RECOVERY));
    }
    #[test]
    fn automatic_saving_mode_is_never_stored() {
        let on = Settings {
            lightweight: true,
            auto_enter_minutes: Some(30),
            close_to_tray: true,
        };
        // The inactivity switch writes nothing and is marked automatic.
        assert_eq!(saved_settings(&on, false, true), (None, true));
        // Saving another setting while it lasts keeps the stored switch off.
        let (saved, auto) = saved_settings(&on, true, false);
        assert_eq!(saved.map(|s| s.lightweight), Some(false));
        assert!(auto);
        // Turning it off ends the automatic state; turning it on by hand is stored.
        let off = Settings {
            lightweight: false,
            ..on.clone()
        };
        assert_eq!(
            saved_settings(&off, true, false),
            (Some(off.clone()), false)
        );
        assert_eq!(saved_settings(&on, false, false), (Some(on.clone()), false));
    }
    #[test]
    fn workload_auto_entry_requires_continuous_inactivity() {
        let now = Instant::now();
        let mut state = Runtime::default();
        state.settings.auto_enter_minutes = Some(2);
        state.inactive_since = Some(now);
        assert!(!state.auto_due(now + Duration::from_secs(119)));
        assert!(state.auto_due(now + Duration::from_secs(120)));
        state.inactive_since = None;
        assert!(!state.auto_due(now + RECOVERY));
    }
}
