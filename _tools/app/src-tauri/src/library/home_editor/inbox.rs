//! Native PC adapter for the desktop inbox. Only the worker opens files or SQLite.
use super::MemoEditor;
use crate::library::{
    auto_tag_inbox::{Schedule, FILES},
    machine_settings,
};
use std::{sync::mpsc, time::Instant};

pub struct IdleInbox {
    schedule: Schedule,
    pending: Option<mpsc::Receiver<InboxReport>>,
}

#[derive(Default)]
pub struct InboxReport {
    pub imported: bool,
    pub recommended: usize,
    pub failed: bool,
}

impl MemoEditor {
    /// Called on the idle worker, including when server sync is disabled.
    pub fn idle_inbox(&self) -> IdleInbox {
        let settings = self
            .0
            .machine_settings_path()
            .or_else(super::machine_settings);
        let profile = settings
            .as_deref()
            .and_then(|p| machine_settings::performance(p).ok())
            .unwrap_or_default();
        if let Some(path) = settings.filter(|_| self.0.machine_settings_path().is_none()) {
            self.0.use_machine_settings(path);
        }
        IdleInbox {
            schedule: Schedule::new(profile.budgets().inbox_success_seconds),
            pending: None,
        }
    }

    pub fn analysis_revision(&self, series: &str) -> u64 {
        self.0.character_changes.analysis_revision(series)
    }

    fn import_inbox(&self) -> InboxReport {
        let mut report = InboxReport::default();
        if self.0.machine_settings_path().is_none() {
            return report;
        }
        let Ok(result) = self.0.run_auto_tag_inbox() else {
            report.failed = true;
            return report;
        };
        for name in &result.processed {
            let Some(last) = result.settings.last.as_ref().and_then(|m| m.get(name)) else {
                report.failed = true;
                continue;
            };
            report.failed |= last.error.is_some();
            if name == FILES[0] && last.imported.contains_key("taggedAssets") {
                report.imported = true;
                report.recommended = last.tagger.as_ref().map_or(0, |c| c.recommend);
                self.0.wake_auto_characters();
            }
        }
        report
    }
}

impl IdleInbox {
    /// Keep checking the clock even after the ordinary asset queue has drained.
    pub fn poll(
        &mut self,
        editor: &MemoEditor,
        inactive: bool,
        now: Instant,
    ) -> Option<InboxReport> {
        if let Some(rx) = &self.pending {
            let report = match rx.try_recv() {
                Ok(report) => report,
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(_) => InboxReport {
                    failed: true,
                    ..Default::default()
                },
            };
            self.pending = None;
            return Some(report);
        }
        if self.schedule.tick(
            Some(&editor.0),
            !inactive || crate::workload::is_restricted(),
            now,
        ) {
            let (finish, completion) = mpsc::channel();
            self.schedule.running(completion);
            let (send, recv) = mpsc::channel();
            self.pending = Some(recv);
            let owner = MemoEditor(editor.0.clone());
            std::thread::spawn(move || {
                let report = owner.import_inbox();
                let _ = finish.send(!report.failed);
                let _ = send.send(report);
            });
        }
        None
    }
}
