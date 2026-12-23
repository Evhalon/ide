use std::time::Duration;

use crate::reload_on_save::{is_reloading, is_starting};

const LATER: Option<Duration> = Some(Duration::from_secs(1));

#[test]
fn waits_while_flutter_reloads() {
    assert!(is_reloading("Flutter run key commands.\n\nPerforming hot reload...   ⣽\n\n", LATER));
    assert!(is_reloading("Reloaded 1 of 700 libraries in 131ms.\nPerforming hot restart...", LATER));
    assert!(is_reloading("Performing hot reload...      45ms\n", LATER));
}

#[test]
fn accepts_keys_once_the_result_is_printed() {
    assert!(!is_reloading("Flutter run key commands.\nr Hot reload.\n", None));
    assert!(!is_reloading(
        "Performing hot reload...      45ms\nReloaded application in 45ms.\n",
        LATER
    ));
    assert!(!is_reloading(
        "Performing hot reload...\nlib/main.dart:3:1: Error: Expected ';'\nTry again after fixing the above error(s).\n",
        LATER
    ));
}

#[test]
fn waits_for_flutter_to_react_to_a_key() {
    assert!(is_reloading("Reloaded application in 45ms.", Some(Duration::from_millis(20))));
}

#[test]
fn waits_until_the_app_is_connected() {
    let building = "Launching lib/main.dart on Chrome in debug mode...\nWaiting for connection...";
    let listed = format!("{building}\nFlutter run key commands.\nr Hot reload.");
    assert!(is_starting(building));
    assert!(is_starting(&listed));
    assert!(!is_starting(&format!("{listed}\nA Dart VM Service on Chrome is available at: x")));
    assert!(!is_starting(
        "Launching lib/main.dart on Pixel in release mode...\nFlutter run key commands."
    ));
    assert!(!is_starting(""), "a cleared terminal says nothing about the build");
}
