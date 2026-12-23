use auto_update::AutoUpdateStatus;
use semver::Version;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UpdateAction {
    Search,
    Check,
    Install,
    Restart,
}

impl UpdateAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Search => "Check for Updates",
            Self::Check => "Check Again",
            Self::Install => "Install and Restart",
            Self::Restart => "Restart Now",
        }
    }
}

/// What the update window says about a step of the update.
#[derive(Debug, PartialEq)]
pub struct UpdateView {
    pub title: String,
    pub detail: String,
    pub installed: String,
    /// The version on offer, once one is found.
    pub found: Option<String>,
    /// How full the bar is, from 0 to 1. `None` when there is nothing to measure.
    pub progress: Option<f32>,
    pub action: Option<UpdateAction>,
}

impl UpdateView {
    pub fn new(status: &AutoUpdateStatus, installed: &Version) -> Self {
        let found = match status {
            AutoUpdateStatus::Available { version }
            | AutoUpdateStatus::Downloading { version, .. }
            | AutoUpdateStatus::Installing { version }
            | AutoUpdateStatus::Updated { version } => Some(short(version)),
            AutoUpdateStatus::Idle
            | AutoUpdateStatus::Checking
            | AutoUpdateStatus::Errored { .. } => None,
        };
        let (title, detail, progress, action) = match status {
            AutoUpdateStatus::Idle => (
                "Asteriden is up to date".into(),
                "You have the latest version.".into(),
                None,
                Some(UpdateAction::Check),
            ),
            AutoUpdateStatus::Checking => (
                "Looking for updates…".into(),
                "This takes a moment.".into(),
                None,
                None,
            ),
            AutoUpdateStatus::Available { version } => (
                format!("Asteriden {} is available", short(version)),
                "When it is installed, Asteriden restarts by itself.".into(),
                None,
                Some(UpdateAction::Install),
            ),
            AutoUpdateStatus::Downloading { version, progress } => {
                let progress = progress.unwrap_or(0.).clamp(0., 1.);
                (
                    format!("Downloading Asteriden {}…", short(version)),
                    format!("{:.0}%. You can keep working.", progress * 100.),
                    Some(progress),
                    None,
                )
            }
            AutoUpdateStatus::Installing { version } => (
                format!("Installing Asteriden {}…", short(version)),
                "Asteriden is about to restart.".into(),
                Some(1.),
                None,
            ),
            AutoUpdateStatus::Updated { version } => (
                format!("Asteriden {} is ready", short(version)),
                "Restart to open the new version.".into(),
                Some(1.),
                Some(UpdateAction::Restart),
            ),
            AutoUpdateStatus::Errored { error } => (
                "The update did not work".into(),
                format!("{error}. Check the connection and try again."),
                None,
                Some(UpdateAction::Check),
            ),
        };
        Self {
            title,
            detail,
            installed: short(installed),
            found,
            progress,
            action,
        }
    }

    /// Before anyone asked, nothing is known about newer versions.
    pub fn not_checked(installed: &Version) -> Self {
        Self {
            title: "Updates".into(),
            detail: "Look for a newer version of Asteriden.".into(),
            installed: short(installed),
            found: None,
            progress: None,
            action: Some(UpdateAction::Search),
        }
    }

    /// Development builds never update themselves.
    pub fn disabled(installed: &Version) -> Self {
        Self {
            title: "Updates are off".into(),
            detail: "This build does not update itself.".into(),
            installed: short(installed),
            found: None,
            progress: None,
            action: None,
        }
    }
}

fn short(version: &Version) -> String {
    format!("{}.{}.{}", version.major, version.minor, version.patch)
}

#[cfg(test)]
mod tests;
