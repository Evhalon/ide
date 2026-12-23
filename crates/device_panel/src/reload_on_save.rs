use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use gpui::{Context, Entity};
use language::{Buffer, BufferEvent};
use project::buffer_store::BufferStoreEvent;

use crate::{DevicePanel, Framework};

/// Joins the files written by one "Save All" into a single reload.
const SAVE_DEBOUNCE: Duration = Duration::from_millis(15);
/// Files changed outside the editor, such as by Git, arrive in several batches.
const EXTERNAL_CHANGE_DEBOUNCE: Duration = Duration::from_millis(300);
/// How long the file watcher may take to report a file that the editor saved.
const SAVE_ECHO: Duration = Duration::from_secs(3);
const BUSY_CHECK_INTERVAL: Duration = Duration::from_millis(25);
/// How long Flutter may take to print that it started working on a key.
const KEY_ECHO: Duration = Duration::from_millis(150);
const MAX_BUSY_WAIT: Duration = Duration::from_secs(20);

impl DevicePanel {
    /// Reloads as soon as the editor saves, without waiting for the file watcher.
    pub(crate) fn watch_saves(&mut self, cx: &mut Context<Self>) {
        for buffer in self.project.read(cx).opened_buffers(cx) {
            cx.subscribe(&buffer, Self::handle_buffer_event).detach();
        }
        let buffer_store = self.project.read(cx).buffer_store().clone();
        cx.subscribe(&buffer_store, |_, _, event, cx| {
            if let BufferStoreEvent::BufferAdded(buffer) = event {
                cx.subscribe(buffer, Self::handle_buffer_event).detach();
            }
        })
        .detach();
    }

    fn handle_buffer_event(
        &mut self,
        buffer: Entity<Buffer>,
        event: &BufferEvent,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, BufferEvent::Saved) || self.sessions.is_empty() {
            return;
        }
        let Some(path) = buffer
            .read(cx)
            .file()
            .and_then(|file| Some(file.as_local()?.abs_path(cx)))
        else {
            return;
        };
        let now = Instant::now();
        self.recent_saves
            .retain(|(_, saved_at)| now.duration_since(*saved_at) < SAVE_ECHO);
        self.recent_saves.push((path.clone(), now));
        self.reload_sources(&[path], SAVE_DEBOUNCE, cx);
    }

    pub(crate) fn reload_external_changes(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let paths = paths
            .into_iter()
            .filter(|path| {
                !self.recent_saves.iter().any(|(saved, saved_at)| {
                    saved == path && saved_at.elapsed() < SAVE_ECHO
                })
            })
            .collect::<Vec<_>>();
        self.reload_sources(&paths, EXTERNAL_CHANGE_DEBOUNCE, cx);
    }

    fn reload_sources(&mut self, paths: &[PathBuf], delay: Duration, cx: &mut Context<Self>) {
        let is_dart = |path: &&PathBuf| path.extension().is_some_and(|name| name == "dart");
        for index in 0..self.sessions.len() {
            let session = &self.sessions[index];
            // Metro and web dev servers watch the files themselves.
            if session.framework == Framework::Flutter
                && paths.iter().filter(is_dart).any(|path| session.contains(Path::new(path)))
            {
                self.queue_key(index, "r", delay, cx);
            }
        }
    }

    /// Flutter drops the keys it receives while it reloads, so a key waits for its turn. A newer
    /// key replaces a waiting one, except that a restart is never downgraded to a reload.
    pub(crate) fn queue_key(
        &mut self,
        index: usize,
        key: &'static str,
        delay: Duration,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.sessions.get_mut(index) else {
            return;
        };
        let key = if session.waiting_key == Some("R") { "R" } else { key };
        session.waiting_key = Some(key);
        let id = session.id;
        session.key_task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let started_at = Instant::now();
            loop {
                let is_sent = this.update(cx, |this, cx| {
                    let Some(session) = this.sessions.iter_mut().find(|session| session.id == id)
                    else {
                        return true;
                    };
                    if session.is_starting(cx)
                        || (session.is_busy(cx) && started_at.elapsed() < MAX_BUSY_WAIT)
                    {
                        return false;
                    }
                    session.waiting_key = None;
                    session.key_sent_at = Some(Instant::now());
                    session.send(key, cx);
                    true
                });
                if is_sent.unwrap_or(true) {
                    break;
                }
                cx.background_executor().timer(BUSY_CHECK_INTERVAL).await;
            }
        });
    }
}

/// Whether the app isn't connected to Flutter yet. On Chrome the key commands are listed before
/// that, and a reload sent in between is compiled but never applied, which breaks the next ones.
pub(crate) fn is_starting(output: &str) -> bool {
    let is_debug = output.contains(" in debug mode...");
    output.contains("Launching ")
        && !(output.contains("Flutter run key commands.")
            && (!is_debug || output.contains("A Dart VM Service on ")))
}

/// Whether Flutter is still working on the last reload, given what it has printed and when the
/// last key was sent.
pub(crate) fn is_reloading(output: &str, since_last_key: Option<Duration>) -> bool {
    if since_last_key.is_some_and(|elapsed| elapsed < KEY_ECHO) {
        return true;
    }
    // The result is printed below the progress line, just before keys are accepted again.
    output
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .is_some_and(|line| line.trim_start().starts_with("Performing hot re"))
}
