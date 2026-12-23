//! The single door to the history on disk, for the whole app.

use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::Result;
use futures::{
    StreamExt as _,
    channel::{mpsc, oneshot},
};
use gpui::{App, Global};
use project::Project;

use crate::{domain::retention::Limits, infrastructure::store::HistoryStore};

type Job = Box<dyn FnOnce(&mut HistoryStore) + Send>;

/// Runs every operation on one background task, in the order of the requests:
/// what is saved first is recorded first, and a list includes what was saved
/// before asking for it.
#[derive(Clone)]
pub struct HistoryService {
    jobs: mpsc::UnboundedSender<Job>,
    records_fake_projects: bool,
}

impl Global for HistoryService {}

impl HistoryService {
    /// Projects on a fake file system belong to tests, which must not reach
    /// the data folder of the user unless they bring their own.
    pub fn new(directory: PathBuf, records_fake_projects: bool, cx: &App) -> Self {
        let (jobs, mut requests) = mpsc::unbounded::<Job>();
        cx.background_executor()
            .spawn(async move {
                let mut store = None;
                while let Some(job) = requests.next().await {
                    if store.is_none() {
                        match HistoryStore::open(&directory, Limits::default()) {
                            Ok(opened) => store = Some(opened),
                            Err(error) => log::error!("can't open the local history: {error:#}"),
                        }
                    }
                    if let Some(store) = store.as_mut() {
                        job(store);
                    }
                }
            })
            .detach();
        Self {
            jobs,
            records_fake_projects,
        }
    }

    pub fn global(cx: &App) -> Self {
        cx.global::<Self>().clone()
    }

    pub fn supports(&self, project: &Project) -> bool {
        project.is_local() && (self.records_fake_projects || !project.fs().is_fake())
    }

    /// Asks something to the history. The receiver fails if it can't be opened.
    pub fn request<R: Send + 'static>(
        &self,
        job: impl FnOnce(&mut HistoryStore) -> Result<R> + Send + 'static,
    ) -> oneshot::Receiver<Result<R>> {
        let (sender, receiver) = oneshot::channel();
        self.send(Box::new(move |store| {
            // The view that asked may be closed by now.
            sender.send(job(store)).ok();
        }));
        receiver
    }

    /// Writes to the history without waiting, then keeps it within its limits.
    pub fn record(&self, job: impl FnOnce(&mut HistoryStore) -> Result<()> + Send + 'static) {
        self.send(Box::new(move |store| {
            let result = job(store).and_then(|()| store.clean_up_if_needed(now_ms()));
            if let Err(error) = result {
                log::error!("can't update the local history: {error:#}");
            }
        }));
    }

    fn send(&self, job: Job) {
        if self.jobs.unbounded_send(job).is_err() {
            log::error!("the local history has stopped");
        }
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}
