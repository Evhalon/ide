use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{
    devices::{Device, DeviceKind},
    run_configurations::RunConfiguration,
};

/// Chrome stops drawing windows that are covered, so a hot reload wouldn't show until the user
/// brings the browser to the front.
const KEEP_BROWSER_AWAKE: [&str; 2] = [
    "--web-browser-flag=--disable-backgrounding-occluded-windows",
    "--web-browser-flag=--disable-renderer-backgrounding",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Framework {
    Flutter,
    Expo,
    ReactNative,
    Web,
}

impl Framework {
    pub fn label(self) -> &'static str {
        match self {
            Self::Flutter => "Flutter",
            Self::Expo => "Expo",
            Self::ReactNative => "React Native",
            Self::Web => "Web",
        }
    }

    pub fn supports_reload(self) -> bool {
        self != Self::Web
    }

    pub fn supports(self, device: &Device) -> bool {
        match self {
            Self::Flutter => true,
            Self::Expo => matches!(
                device.kind,
                DeviceKind::IosSimulator
                    | DeviceKind::AndroidDevice
                    | DeviceKind::AndroidEmulator
                    | DeviceKind::Browser
            ),
            Self::ReactNative => !matches!(device.kind, DeviceKind::Browser | DeviceKind::Desktop),
            Self::Web => device.kind == DeviceKind::Browser,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackageManager {
    Npm,
    Pnpm,
    Yarn,
    Bun,
}

impl PackageManager {
    pub const LOCKFILES: [(&'static str, Self); 5] = [
        ("pnpm-lock.yaml", Self::Pnpm),
        ("yarn.lock", Self::Yarn),
        ("bun.lock", Self::Bun),
        ("bun.lockb", Self::Bun),
        ("package-lock.json", Self::Npm),
    ];

    pub fn program(self) -> &'static str {
        match self {
            Self::Npm => "npm",
            Self::Pnpm => "pnpm",
            Self::Yarn => "yarn",
            Self::Bun => "bun",
        }
    }

    fn execute(self, args: &[&str]) -> (String, Vec<String>) {
        let (program, prefix) = match self {
            Self::Npm => ("npx", None),
            Self::Pnpm => ("pnpm", Some("exec")),
            Self::Yarn => ("yarn", Some("run")),
            Self::Bun => ("bunx", None),
        };
        (
            program.to_string(),
            prefix
                .into_iter()
                .chain(args.iter().copied())
                .map(str::to_string)
                .collect(),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppProject {
    pub name: String,
    pub root: PathBuf,
    pub framework: Framework,
    pub package_manager: PackageManager,
    pub script: Option<String>,
    /// The `flutter` executable of the SDK version the project asks for.
    pub flutter_program: String,
    pub configurations: Vec<RunConfiguration>,
    /// Local packages outside the app folder that the app is built from.
    pub modules: Vec<PathBuf>,
    /// See [`crate::web_base::web_base`].
    pub web_base: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandRole {
    App,
    Bundler,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchCommand {
    pub label: String,
    pub program: String,
    pub args: Vec<String>,
    pub role: CommandRole,
}

impl AppProject {
    pub fn from_pubspec(contents: &str, root: &Path) -> Option<Self> {
        let pubspec: serde_yaml::Value = serde_yaml::from_str(contents).ok()?;
        let sdk = pubspec
            .get("dependencies")?
            .get("flutter")?
            .get("sdk")?
            .as_str()?;
        if sdk != "flutter" {
            return None;
        }
        Some(Self {
            name: pubspec.get("name")?.as_str()?.to_string(),
            root: root.to_path_buf(),
            framework: Framework::Flutter,
            package_manager: PackageManager::Npm,
            script: None,
            flutter_program: "flutter".to_string(),
            configurations: Vec::new(),
            modules: Vec::new(),
            web_base: None,
        })
    }

    pub fn from_package_json(
        contents: &str,
        root: &Path,
        package_manager: PackageManager,
    ) -> Option<Self> {
        let package: Value = serde_json::from_str(contents).ok()?;
        let has_dependency = |name: &str| {
            package
                .get("dependencies")
                .and_then(|dependencies| dependencies.get(name))
                .is_some()
        };
        let script = ["dev", "start"].into_iter().find(|name| {
            package
                .get("scripts")
                .and_then(|scripts| scripts.get(name))
                .is_some()
        });
        let framework = if has_dependency("expo") {
            Framework::Expo
        } else if has_dependency("react-native") {
            Framework::ReactNative
        } else if script.is_some() {
            Framework::Web
        } else {
            return None;
        };
        let name = package
            .get("name")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| Some(root.file_name()?.to_string_lossy().into_owned()))?;
        Some(Self {
            name,
            root: root.to_path_buf(),
            framework,
            package_manager,
            script: script.map(str::to_string),
            flutter_program: "flutter".to_string(),
            configurations: Vec::new(),
            modules: Vec::new(),
            web_base: None,
        })
    }

    pub fn launch_commands(
        &self,
        device: &Device,
        configuration: Option<&RunConfiguration>,
    ) -> Vec<LaunchCommand> {
        if !self.framework.supports(device) {
            return Vec::new();
        }
        let app_label = format!("{} ({})", self.name, device.name);
        let app = |(program, args): (String, Vec<String>)| LaunchCommand {
            label: app_label.clone(),
            program,
            args,
            role: CommandRole::App,
        };
        match self.framework {
            Framework::Flutter => {
                let mut args = vec!["run".to_string(), "-d".to_string(), device.id.clone()];
                if device.kind == DeviceKind::Browser {
                    args.extend(KEEP_BROWSER_AWAKE.map(str::to_string));
                }
                if let Some(configuration) = configuration {
                    if let Some(entrypoint) = &configuration.entrypoint {
                        args.extend(["-t".to_string(), entrypoint.to_string_lossy().into_owned()]);
                    }
                    if let Some(flavor) = &configuration.flavor {
                        args.extend(["--flavor".to_string(), flavor.clone()]);
                    }
                    args.extend(configuration.args.iter().cloned());
                }
                vec![app((self.flutter_program.clone(), args))]
            }
            Framework::Expo => {
                let target = match device.kind {
                    DeviceKind::Browser => "--web",
                    DeviceKind::AndroidDevice | DeviceKind::AndroidEmulator => "--android",
                    DeviceKind::IosSimulator | DeviceKind::IosDevice | DeviceKind::Desktop => {
                        "--ios"
                    }
                };
                vec![app(self.package_manager.execute(&["expo", "start", target]))]
            }
            Framework::ReactNative => {
                let (program, args) = self.package_manager.execute(&["react-native", "start"]);
                let run_args = if device.kind.is_ios() {
                    ["react-native", "run-ios", "--no-packager", "--udid", &device.id]
                } else {
                    [
                        "react-native",
                        "run-android",
                        "--no-packager",
                        "--deviceId",
                        &device.id,
                    ]
                };
                vec![
                    LaunchCommand {
                        label: format!("Metro ({})", self.name),
                        program,
                        args,
                        role: CommandRole::Bundler,
                    },
                    app(self.package_manager.execute(&run_args)),
                ]
            }
            Framework::Web => self
                .script
                .iter()
                .map(|script| {
                    app((
                        self.package_manager.program().to_string(),
                        vec!["run".to_string(), script.clone()],
                    ))
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::DeviceState;
    use pretty_assertions::assert_eq;

    fn device(kind: DeviceKind, id: &str) -> Device {
        Device {
            id: id.to_string(),
            name: "Test".to_string(),
            detail: String::new(),
            kind,
            state: DeviceState::Running,
        }
    }

    fn package(contents: &str, package_manager: PackageManager) -> Option<AppProject> {
        AppProject::from_package_json(contents, Path::new("/work/app"), package_manager)
    }

    fn command_lines(project: &AppProject, device: &Device) -> Vec<String> {
        project
            .launch_commands(device, None)
            .into_iter()
            .map(|command| format!("{} {}", command.program, command.args.join(" ")))
            .collect()
    }

    #[test]
    fn detects_flutter_apps_and_ignores_dart_packages() {
        let app = AppProject::from_pubspec(
            "name: shop\ndependencies:\n  flutter:\n    sdk: flutter\n",
            Path::new("/work/shop"),
        )
        .expect("flutter app");
        assert_eq!(app.framework, Framework::Flutter);
        assert_eq!(
            command_lines(&app, &device(DeviceKind::Browser, "chrome")),
            ["flutter run -d chrome --web-browser-flag=--disable-backgrounding-occluded-windows --web-browser-flag=--disable-renderer-backgrounding"]
        );
        for contents in ["name: cli\ndependencies:\n  path: any\n", "name: [broken"] {
            assert_eq!(AppProject::from_pubspec(contents, Path::new("/work")), None);
        }
    }

    #[test]
    fn run_configurations_add_entrypoint_flavor_and_arguments() {
        let app = AppProject::from_pubspec(
            "name: shop\ndependencies:\n  flutter:\n    sdk: flutter\n",
            Path::new("/work/shop"),
        )
        .expect("flutter app");
        let configuration = RunConfiguration {
            name: "Staging".to_string(),
            entrypoint: Some("lib/main_staging.dart".into()),
            flavor: Some("staging".to_string()),
            args: vec!["--web-port".to_string(), "8090".to_string()],
            device: Some("chrome".to_string()),
        };
        let commands =
            app.launch_commands(&device(DeviceKind::Browser, "chrome"), Some(&configuration));
        assert_eq!(
            commands[0].args[3 + KEEP_BROWSER_AWAKE.len()..].join(" "),
            "-t lib/main_staging.dart --flavor staging --web-port 8090"
        );
    }

    #[test]
    fn expo_takes_precedence_over_react_native() {
        let app = package(
            r#"{"name":"m","dependencies":{"expo":"1","react-native":"1"},"scripts":{"start":"expo start"}}"#,
            PackageManager::Pnpm,
        )
        .expect("expo app");
        assert_eq!(app.framework, Framework::Expo);
        assert_eq!(
            command_lines(&app, &device(DeviceKind::IosSimulator, "SIM")),
            ["pnpm exec expo start --ios"]
        );
    }

    #[test]
    fn react_native_starts_metro_and_targets_the_device() {
        let app = package(
            r#"{"name":"m","dependencies":{"react-native":"1"}}"#,
            PackageManager::Npm,
        )
        .expect("react native app");
        assert_eq!(
            command_lines(&app, &device(DeviceKind::IosSimulator, "SIM")),
            [
                "npx react-native start",
                "npx react-native run-ios --no-packager --udid SIM"
            ]
        );
        assert_eq!(
            command_lines(&app, &device(DeviceKind::AndroidEmulator, "emulator-5554"))[1],
            "npx react-native run-android --no-packager --deviceId emulator-5554"
        );
        assert!(command_lines(&app, &device(DeviceKind::Browser, "chrome")).is_empty());
    }

    #[test]
    fn web_prefers_the_dev_script() {
        let app = package(
            r#"{"scripts":{"start":"node .","dev":"vite"}}"#,
            PackageManager::Pnpm,
        )
        .expect("web app");
        assert_eq!(app.name, "app");
        assert_eq!(
            command_lines(&app, &device(DeviceKind::Browser, "chrome")),
            ["pnpm run dev"]
        );
        assert_eq!(package(r#"{"name":"library"}"#, PackageManager::Npm), None);
    }
}
