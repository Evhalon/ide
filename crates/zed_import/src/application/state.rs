use extension_host::ExtensionStore;
use gpui::{App, AppContext as _, AsyncApp, Context, Entity, Global, TaskExt as _};
use remote::{RemoteConnectionOptions, SshConnectionOptions};
use workspace::{SerializedWorkspaceLocation, WorkspaceDb};

use super::import::{detect, import_files};
use crate::{
    domain::{
        kind::ImportKind,
        plan::ImportPlan,
        recent::RecentProject,
        report::{ImportOutcome, ImportReport},
    },
    infrastructure::{locations::Locations, recent_projects::path_list},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Detecting,
    Ready,
    Importing,
}

/// Outlives the settings window, so closing it does not interrupt an import.
pub struct ZedImport {
    pub phase: Phase,
    pub plan: ImportPlan,
    pub report: Option<ImportReport>,
}

struct GlobalZedImport(Entity<ZedImport>);

impl Global for GlobalZedImport {}

impl ZedImport {
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(existing) = cx.try_global::<GlobalZedImport>() {
            return existing.0.clone();
        }
        let state = cx.new(|_| Self {
            phase: Phase::Ready,
            plan: ImportPlan::default(),
            report: None,
        });
        cx.set_global(GlobalZedImport(state.clone()));
        state
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.phase != Phase::Ready {
            return;
        }
        self.phase = Phase::Detecting;
        let plan =
            cx.background_spawn(async { detect(&Locations::zed(), &Locations::asteriden()) });
        cx.spawn(async move |this, cx| {
            let plan = plan.await;
            this.update(cx, |this, cx| {
                this.plan = plan;
                this.phase = Phase::Ready;
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
        cx.notify();
    }

    pub fn import(&mut self, cx: &mut Context<Self>) {
        if self.phase != Phase::Ready || !self.plan.can_import() {
            return;
        }
        self.phase = Phase::Importing;
        self.report = None;
        let timestamp = chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string();
        let files = cx.background_spawn(async move {
            import_files(&Locations::zed(), &Locations::asteriden(), &timestamp)
        });
        cx.spawn(async move |this, cx| {
            let files = files.await;
            let mut report = files.report;
            let mut recent = import_projects(files.projects, cx).await;
            recent.errors.extend(files.project_errors);
            report.push(recent);
            this.update(cx, |this, cx| {
                if report.imported(ImportKind::Extensions) > 0
                    && let Some(store) = ExtensionStore::try_global(cx)
                {
                    let reload = store.update(cx, |store, cx| store.reload(None, cx));
                    cx.background_spawn(reload).detach();
                }
                this.report = Some(report);
                this.phase = Phase::Ready;
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
        cx.notify();
    }
}

async fn import_projects(projects: Vec<RecentProject>, cx: &mut AsyncApp) -> ImportOutcome {
    let mut outcome = ImportOutcome::new(ImportKind::RecentProjects);
    let database = cx.update(|cx| WorkspaceDb::global(cx));
    for project in projects {
        let paths = path_list(&project);
        let location = match project.remote {
            None => SerializedWorkspaceLocation::Local,
            Some(target) => SerializedWorkspaceLocation::Remote(RemoteConnectionOptions::Ssh(
                SshConnectionOptions {
                    host: target.host.into(),
                    port: target.port,
                    username: target.user,
                    ..Default::default()
                },
            )),
        };
        match database
            .import_recent_project(location, paths, project.timestamp)
            .await
        {
            Ok(true) => outcome.imported += 1,
            Ok(false) => outcome.kept += 1,
            Err(error) => outcome.errors.push(format!("Recent projects: {error:#}")),
        }
    }
    outcome
}
