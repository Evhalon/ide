use super::*;

fn view(status: AutoUpdateStatus) -> UpdateView {
    UpdateView::new(&status, &"1.35.0+stable.12.abc".parse().unwrap())
}

#[test]
fn offers_the_install_only_when_a_version_is_found() {
    let version = Version::new(1, 35, 1);
    let found = view(AutoUpdateStatus::Available { version });
    assert_eq!(found.title, "Asteriden 1.35.1 is available");
    assert_eq!(found.action, Some(UpdateAction::Install));
    assert_eq!(found.installed, "1.35.0");
    assert_eq!(found.found.as_deref(), Some("1.35.1"));

    assert_eq!(view(AutoUpdateStatus::Checking).action, None);
    assert_eq!(view(AutoUpdateStatus::Checking).found, None);
    assert_eq!(
        view(AutoUpdateStatus::Idle).action,
        Some(UpdateAction::Check)
    );
}

#[test]
fn shows_the_progress_of_the_download() {
    let version = Version::new(1, 35, 1);
    let downloading = |progress| {
        view(AutoUpdateStatus::Downloading {
            version: version.clone(),
            progress,
        })
    };
    assert_eq!(downloading(None).progress, Some(0.));
    assert_eq!(downloading(Some(1.5)).progress, Some(1.));
    assert!(downloading(Some(0.454)).detail.starts_with("45%"));
}
