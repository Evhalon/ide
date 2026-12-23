use super::*;
use pretty_assertions::assert_eq;

fn configuration(args: &[&str]) -> RunConfiguration {
    RunConfiguration {
        name: "Web".to_string(),
        entrypoint: Some(PathBuf::from("/work/app/lib/main.dart")),
        flavor: None,
        args: args.iter().map(|arg| arg.to_string()).collect(),
        device: None,
    }
}

#[test]
fn extracts_the_device_and_the_flavor() {
    for args in [
        ["-d", "chrome", "--flavor", "staging", "--web-port", "8090"].as_slice(),
        &[
            "--device-id=chrome",
            "--flavor=staging",
            "--web-port",
            "8090",
        ],
    ] {
        let localized = localize(configuration(args), Path::new("/work/app")).expect("own app");
        assert_eq!(localized.entrypoint, Some(PathBuf::from("lib/main.dart")));
        assert_eq!(localized.flavor.as_deref(), Some("staging"));
        assert_eq!(localized.device.as_deref(), Some("chrome"));
        assert_eq!(localized.args, ["--web-port", "8090"]);
    }
}

#[test]
fn keeps_dart_defines() {
    let localized = localize(
        configuration(&["--dart-define=ENV=test", "--debug"]),
        Path::new("/work/app"),
    )
    .expect("own app");
    assert_eq!(localized.args, ["--dart-define=ENV=test", "--debug"]);
}

#[test]
fn ignores_configurations_of_other_apps() {
    assert_eq!(localize(configuration(&[]), Path::new("/work/other")), None);
}
