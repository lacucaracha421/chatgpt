use super::*;

pub(super) const NAMES: [&str; 9] = [
    "대기",
    "오른쪽 이동",
    "왼쪽 이동",
    "인사",
    "점프",
    "실패",
    "대기 요청",
    "작업 중",
    "완료",
];
const WALK: &[u64] = &[120, 120, 120, 120, 120, 120, 120, 220];
const TIMES: [&[u64]; 9] = [
    &[1680, 660, 660, 840, 840, 1920],
    WALK,
    WALK,
    &[140, 140, 140, 280],
    &[140, 140, 140, 140, 280],
    &[140, 140, 140, 140, 140, 140, 140, 240],
    &[150, 150, 150, 150, 150, 260],
    &[120, 120, 120, 120, 120, 220],
    &[150, 150, 150, 150, 150, 280],
];

pub(super) fn playback(s: &Settings, row: u8) -> Playback {
    s.motions.get(&row).cloned().unwrap_or(Playback {
        speed: 100,
        repeat: true,
    })
}
#[derive(Default)]
pub(super) struct Player {
    started: Option<(u8, Instant, u16, bool)>,
}

impl Player {
    pub(super) fn frame(&mut self, s: &Settings, row: u8, now: Instant, reduce: bool) -> i32 {
        if reduce {
            self.started = None;
            return 0;
        }
        let p = playback(s, row);
        let start = match self.started {
            Some((r, ts, speed, repeat)) if r == row && speed == p.speed && repeat == p.repeat => {
                ts
            }
            _ => {
                self.started = Some((row, now, p.speed, p.repeat));
                now
            }
        };
        let spans = TIMES[row as usize];
        let mut elapsed =
            now.saturating_duration_since(start).as_millis() as u64 * u64::from(p.speed) / 100;
        if p.repeat {
            elapsed %= spans.iter().sum::<u64>();
        }
        for (frame, duration) in spans.iter().enumerate() {
            if elapsed < *duration {
                return frame as i32;
            }
            elapsed -= duration;
        }
        (spans.len() - 1) as i32
    }
}

#[derive(Default)]
pub(super) struct Activity {
    last: Option<Instant>,
    working: Option<Instant>,
    failure: i64,
    outcome: Option<(u8, Instant)>,
    paused: bool,
}
impl Activity {
    pub(super) fn row(&mut self, follow: bool, now: Instant) -> u8 {
        if !follow {
            *self = Self::default();
            return 0;
        }
        if self
            .last
            .is_none_or(|ts| now.duration_since(ts) >= Duration::from_millis(240))
        {
            self.last = Some(now);
            let jobs = app_lib::pc_activity::activity_snapshot().jobs;
            let ms = chrono::Utc::now().timestamp_millis();
            // Match the status center. Avoid flashing on quick saves or queued work.
            let running = jobs
                .iter()
                .any(|j| j.state == "running" && ms - j.started_at > 1000);
            self.paused = jobs.iter().any(|j| j.state == "paused");
            let failure = jobs
                .iter()
                .filter(|j| j.state == "failed")
                .map(|j| j.finished_at.unwrap_or(j.started_at))
                .max()
                .unwrap_or_default();
            if running {
                self.working.get_or_insert(now);
                self.outcome = None;
            } else if self.working.is_some_and(|ts| {
                now.duration_since(ts) >= Duration::from_secs(1)
                    || failure > self.failure
                    || self.paused
            }) {
                self.working = None;
                self.outcome =
                    (!self.paused).then_some((if failure > self.failure { 5 } else { 8 }, now));
            }
            if self.working.is_none() {
                self.failure = failure;
            }
        }
        if self.working.is_some() {
            return 7;
        }
        if self.paused {
            return 6;
        }
        self.outcome
            .filter(|(_, ts)| now.duration_since(*ts) < Duration::from_millis(2400))
            .map_or(0, |(row, _)| row)
    }
}
