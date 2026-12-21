//! Adapter for a native window using the same persisted machine settings,
//! inactivity clock and recovery budget as the webview host.
use super::*;
use crate::{
    library::machine_settings,
    performance::{self, Profile as Machine},
};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub light: bool,
    pub automatic: bool,
    pub restricted: bool,
    pub minutes: Option<u32>,
    pub tray: bool,
    pub available: bool,
    pub hidden: bool,
    pub main: bool,
    pub selected: bool,
    pub configured: bool,
}

pub fn setup(path: &Path, tray: bool) -> Result<(), &'static str> {
    let settings = machine_settings::workload(path).map_err(|_| "이 PC의 절약 설정 확인 실패")?;
    performance::setup(path).map_err(|_| "이 PC의 성능 설정 확인 실패")?;
    let _ = LAUNCH_STARTED.set(Instant::now());
    let mut state = runtime().lock().unwrap_or_else(|p| p.into_inner());
    state.settings = settings;
    state.path = Some(path.into());
    state.tray_available = tray;
    Ok(())
}

pub fn restricted() -> bool {
    is_restricted()
}

pub fn status() -> State {
    let state = runtime().lock().unwrap_or_else(|p| p.into_inner());
    let main = performance::budgets() == Machine::Main.budgets();
    let selected = state
        .path
        .as_ref()
        .and_then(|p| machine_settings::performance(p).ok())
        .map_or(main, |m| m == Machine::Main);
    State {
        light: state.settings.lightweight,
        automatic: state.auto_entered,
        restricted: state.restricted(Instant::now()),
        minutes: state.settings.auto_enter_minutes,
        tray: state.settings.close_to_tray,
        available: state.tray_available,
        hidden: state.hidden,
        main,
        selected,
        configured: state.path.is_some(),
    }
}

pub enum Change {
    Light,
    ToggleTray,
    Auto(Option<u32>),
    Machine(bool),
}

pub fn update(change: Change) -> Result<bool, &'static str> {
    let mut state = runtime().lock().unwrap_or_else(|p| p.into_inner());
    let path = state.path.as_ref().ok_or("이 PC의 설정 경로 확인 필요")?;
    let mut settings = state.settings.clone();
    match change {
        Change::Machine(main) => {
            machine_settings::set_performance(
                path,
                if main { Machine::Main } else { Machine::Laptop },
            )
            .map_err(|_| "성능 설정 저장 실패")?;
            return Ok(false);
        }
        Change::Light => settings.lightweight = !settings.lightweight,
        Change::ToggleTray => settings.close_to_tray = !settings.close_to_tray,
        Change::Auto(minutes) => {
            if minutes.is_some_and(|m| !(1..=1440).contains(&m)) {
                return Err("1~1440 사이의 정수 입력 필요");
            }
            settings.auto_enter_minutes = minutes;
        }
    }
    let (saved, automatic) = saved_settings(&settings, state.auto_entered, false);
    if let Some(saved) = saved {
        machine_settings::set_workload(path, saved).map_err(|_| "절약 설정 저장 실패")?;
    }
    let trim = !state.settings.lightweight && settings.lightweight;
    state.set(settings, Instant::now());
    state.auto_entered = automatic;
    Ok(trim)
}

pub fn close_to_tray() -> bool {
    let state = runtime().lock().unwrap_or_else(|p| p.into_inner());
    state.tray_available && state.settings.close_to_tray
}

pub fn activity(hidden: bool, focused: bool) -> bool {
    WINDOW_ACTIVITY.record(hidden, focused);
    let now = Instant::now();
    let mut state = runtime().lock().unwrap_or_else(|p| p.into_inner());
    let trim = hidden && !state.hidden;
    state.hidden = hidden;
    if !hidden && focused {
        state.inactive_since = None;
    } else {
        state.inactive_since.get_or_insert(now);
    }
    if state.auto_due(now) {
        let mut settings = state.settings.clone();
        settings.lightweight = true;
        state.set(settings, now);
        state.auto_entered = true;
        return true;
    }
    trim
}
