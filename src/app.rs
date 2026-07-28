use crate::jj;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Log,
    Status,
}

// Running `jj log`/`jj status` ourselves touches lock files under .jj/,
// which the watcher sees and reports back to us. Without a floor on refresh
// frequency that turns into a self-triggered busy loop.
const MIN_REFRESH_INTERVAL: Duration = Duration::from_millis(500);

pub struct App {
    pub repo_path: PathBuf,
    pub log_text: String,
    pub status_text: String,
    pub log_scroll: u16,
    pub status_scroll: u16,
    pub focus: Pane,
    pub last_refresh: Option<Instant>,
    pub last_error: Option<String>,
    pub refresh_count: u64,
    refresh_pending: bool,
}

impl App {
    pub fn new(repo_path: PathBuf) -> Self {
        Self {
            repo_path,
            log_text: String::new(),
            status_text: String::new(),
            log_scroll: 0,
            status_scroll: 0,
            focus: Pane::Log,
            last_refresh: None,
            last_error: None,
            refresh_count: 0,
            refresh_pending: false,
        }
    }

    /// Called when the watcher reports a filesystem change. Refreshes
    /// immediately unless we refreshed too recently, in which case the
    /// refresh is deferred until [`Self::flush_pending_refresh`] allows it.
    pub fn request_refresh(&mut self) {
        if self.due_for_refresh() {
            self.refresh();
        } else {
            self.refresh_pending = true;
        }
    }

    /// Called on every tick; performs a deferred refresh once the minimum
    /// interval has elapsed.
    pub fn flush_pending_refresh(&mut self) {
        if self.refresh_pending && self.due_for_refresh() {
            self.refresh();
        }
    }

    fn due_for_refresh(&self) -> bool {
        match self.last_refresh {
            Some(t) => t.elapsed() >= MIN_REFRESH_INTERVAL,
            None => true,
        }
    }

    pub fn refresh(&mut self) {
        match jj::snapshot(&self.repo_path) {
            Ok(out) => {
                self.log_text = out.log;
                self.status_text = out.status;
                self.last_error = None;
            }
            Err(e) => {
                self.last_error = Some(e.to_string());
            }
        }
        self.last_refresh = Some(Instant::now());
        self.refresh_count += 1;
        self.refresh_pending = false;
    }

    pub fn toggle_focus(&mut self) {
        self.focus = match self.focus {
            Pane::Log => Pane::Status,
            Pane::Status => Pane::Log,
        };
    }

    pub fn scroll_up(&mut self, amount: u16) {
        let s = self.scroll_mut();
        *s = s.saturating_sub(amount);
    }

    pub fn scroll_down(&mut self, amount: u16) {
        let s = self.scroll_mut();
        *s = s.saturating_add(amount);
    }

    fn scroll_mut(&mut self) -> &mut u16 {
        match self.focus {
            Pane::Log => &mut self.log_scroll,
            Pane::Status => &mut self.status_scroll,
        }
    }
}
