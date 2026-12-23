use std::{
    path::PathBuf,
    process::Output,
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result, anyhow, bail};
use futures::{FutureExt as _, future::join_all};
use gpui::BackgroundExecutor;
use serde::Deserialize;
use serde_json::Value;
use ui::IconName;
use util::{
    ResultExt as _,
    command::{Stdio, new_command},
};

const QUERY_TIMEOUT: Duration = Duration::from_secs(15);
const BOOT_TIMEOUT: Duration = Duration::from_secs(180);
const BOOT_POLL_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    IosSimulator,
    IosDevice,
    AndroidEmulator,
    AndroidDevice,
    Browser,
    Desktop,
}

impl DeviceKind {
    pub fn icon(self) -> IconName {
        match self {
            Self::Browser => IconName::Public,
            _ => IconName::Screen,
        }
    }

    pub fn is_ios(self) -> bool {
        matches!(self, Self::IosSimulator | Self::IosDevice)
    }

    pub fn is_virtual(self) -> bool {
        matches!(self, Self::IosSimulator | Self::AndroidEmulator)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceState {
    Running,
    Off,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// The identifier that `flutter`, `react-native`, `adb` and `simctl` accept.
    pub id: String,
    pub name: String,
    pub detail: String,
    pub kind: DeviceKind,
    pub state: DeviceState,
}

impl Device {
    /// Android emulators only get a serial once they boot, so their name is what stays the same.
    pub fn key(&self) -> &str {
        match self.kind {
            DeviceKind::AndroidEmulator => &self.name,
            _ => &self.id,
        }
    }
}

pub async fn discover(executor: &BackgroundExecutor) -> Vec<Device> {
    let (ios_devices, simulators, android) = futures::join!(
        discover_ios_devices(executor),
        discover_simulators(executor),
        discover_android(executor),
    );
    let mut devices = Vec::new();
    devices.extend(ios_devices.log_err().unwrap_or_default());
    devices.extend(simulators.log_err().unwrap_or_default());
    devices.extend(android);
    devices.sort_by_key(|device| match device.state {
        DeviceState::Running => 0,
        DeviceState::Off => 1,
        DeviceState::Unavailable => 2,
    });
    let (desktop_id, desktop_name) = if cfg!(target_os = "macos") {
        ("macos", "macOS")
    } else if cfg!(target_os = "windows") {
        ("windows", "Windows")
    } else {
        ("linux", "Linux")
    };
    for (id, name, detail, kind) in [
        ("chrome", "Chrome", "Web", DeviceKind::Browser),
        (desktop_id, desktop_name, "Desktop", DeviceKind::Desktop),
    ] {
        devices.push(Device {
            id: id.to_string(),
            name: name.to_string(),
            detail: detail.to_string(),
            kind,
            state: DeviceState::Running,
        });
    }
    devices
}

/// Boots a virtual device and returns it once apps can be installed on it.
pub async fn boot(device: Device, executor: &BackgroundExecutor) -> Result<Device> {
    match device.kind {
        DeviceKind::IosSimulator => {
            run(
                "xcrun",
                &["simctl", "bootstatus", &device.id, "-b"],
                BOOT_TIMEOUT,
                executor,
            )
            .await?;
            run("open", &["-a", "Simulator"], QUERY_TIMEOUT, executor).await?;
            Ok(Device {
                state: DeviceState::Running,
                ..device
            })
        }
        DeviceKind::AndroidEmulator => {
            let mut emulator = new_command(android_tool("emulator", "emulator"))
                .args(["-avd", &device.name])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .context("starting the Android emulator")?;
            let started_at = Instant::now();
            while started_at.elapsed() < BOOT_TIMEOUT {
                executor.timer(BOOT_POLL_INTERVAL).await;
                if let Some(status) = emulator.try_status()? {
                    bail!("the emulator {} exited early ({status})", device.name);
                }
                let running = discover_running_android(executor)
                    .await
                    .log_err()
                    .unwrap_or_default()
                    .into_iter()
                    .find(|candidate| {
                        candidate.key() == device.key() && candidate.state == DeviceState::Running
                    });
                if let Some(running) = running
                    && adb(&["-s", &running.id, "shell", "getprop", "sys.boot_completed"], executor)
                        .await
                        .is_ok_and(|output| output.trim() == "1")
                {
                    executor
                        .spawn(async move { emulator.status().await.log_err() })
                        .detach();
                    return Ok(running);
                }
            }
            bail!("{} did not finish booting in time", device.name)
        }
        _ => Ok(device),
    }
}

pub async fn shut_down(device: Device, executor: &BackgroundExecutor) -> Result<()> {
    match device.kind {
        DeviceKind::IosSimulator => {
            run(
                "xcrun",
                &["simctl", "shutdown", &device.id],
                BOOT_TIMEOUT,
                executor,
            )
            .await?;
        }
        DeviceKind::AndroidEmulator => {
            adb(&["-s", &device.id, "emu", "kill"], executor).await?;
        }
        _ => {}
    }
    Ok(())
}

/// Restarting adb recovers phones and emulators that stopped showing up.
pub async fn restart_adb(executor: &BackgroundExecutor) -> Result<()> {
    adb(&["kill-server"], executor).await?;
    adb(&["start-server"], executor).await?;
    Ok(())
}

async fn discover_simulators(executor: &BackgroundExecutor) -> Result<Vec<Device>> {
    if !cfg!(target_os = "macos") {
        return Ok(Vec::new());
    }
    let output = run(
        "xcrun",
        &["simctl", "list", "devices", "available", "--json"],
        QUERY_TIMEOUT,
        executor,
    )
    .await?;
    parse_simulators(&output)
}

async fn discover_ios_devices(executor: &BackgroundExecutor) -> Result<Vec<Device>> {
    if !cfg!(target_os = "macos") {
        return Ok(Vec::new());
    }
    // `devicectl` only guarantees a stable format for the JSON it writes to a file.
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("devices.json");
    run(
        "xcrun",
        &[
            "devicectl",
            "list",
            "devices",
            "--json-output",
            &path.to_string_lossy(),
        ],
        QUERY_TIMEOUT,
        executor,
    )
    .await?;
    parse_ios_devices(&std::fs::read_to_string(path)?)
}

async fn discover_android(executor: &BackgroundExecutor) -> Vec<Device> {
    let emulator = android_tool("emulator", "emulator");
    let (running, installed) = futures::join!(
        discover_running_android(executor),
        run(&emulator, &["-list-avds"], QUERY_TIMEOUT, executor),
    );
    // Machines without the Android SDK are expected, so failures here aren't worth reporting.
    let mut devices = running.unwrap_or_default();
    for name in parse_avds(&installed.unwrap_or_default()) {
        if !devices.iter().any(|device| device.key() == name) {
            devices.push(Device {
                id: name.clone(),
                name,
                detail: "Android emulator".to_string(),
                kind: DeviceKind::AndroidEmulator,
                state: DeviceState::Off,
            });
        }
    }
    devices
}

async fn discover_running_android(executor: &BackgroundExecutor) -> Result<Vec<Device>> {
    let mut devices = parse_adb_devices(&adb(&["devices", "-l"], executor).await?);
    let names = join_all(devices.iter().map(|device| {
        let id = device.id.clone();
        let is_emulator = device.kind == DeviceKind::AndroidEmulator;
        async move {
            if !is_emulator {
                return None;
            }
            let output = adb(&["-s", &id, "emu", "avd", "name"], executor).await.ok()?;
            output.lines().next().map(|name| name.trim().to_string())
        }
    }))
    .await;
    for (device, name) in devices.iter_mut().zip(names) {
        if let Some(name) = name.filter(|name| !name.is_empty()) {
            device.name = name;
        }
    }
    Ok(devices)
}

fn parse_simulators(json: &str) -> Result<Vec<Device>> {
    #[derive(Deserialize)]
    struct Simulator {
        udid: String,
        name: String,
        state: String,
    }
    #[derive(Deserialize)]
    struct Simulators {
        devices: std::collections::BTreeMap<String, Vec<Simulator>>,
    }
    let simulators: Simulators = serde_json::from_str(json).context("parsing simctl output")?;
    Ok(simulators
        .devices
        .into_iter()
        .rev()
        .filter_map(|(runtime, simulators)| {
            let runtime = runtime.rsplit('.').next()?.to_string();
            let (platform, version) = runtime.split_once('-')?;
            // Flutter and React Native don't target watchOS, tvOS or visionOS.
            (platform == "iOS").then(|| {
                let detail = format!("iOS {} simulator", version.replace('-', "."));
                simulators.into_iter().map(move |simulator| Device {
                    id: simulator.udid,
                    name: simulator.name,
                    detail: detail.clone(),
                    kind: DeviceKind::IosSimulator,
                    state: if simulator.state == "Booted" {
                        DeviceState::Running
                    } else {
                        DeviceState::Off
                    },
                })
            })
        })
        .flatten()
        .collect())
}

fn parse_ios_devices(json: &str) -> Result<Vec<Device>> {
    let output: Value = serde_json::from_str(json).context("parsing devicectl output")?;
    let devices = output
        .pointer("/result/devices")
        .and_then(Value::as_array)
        .context("devicectl returned no device list")?;
    Ok(devices
        .iter()
        .filter_map(|device| {
            let text = |pointer: &str| device.pointer(pointer).and_then(Value::as_str);
            if text("/hardwareProperties/platform")? != "iOS"
                || text("/hardwareProperties/reality") == Some("virtual")
            {
                return None;
            }
            let model = text("/hardwareProperties/marketingName").unwrap_or("iPhone");
            let version = text("/deviceProperties/osVersionNumber").unwrap_or_default();
            Some(Device {
                id: text("/hardwareProperties/udid")?.to_string(),
                name: text("/deviceProperties/name").unwrap_or(model).to_string(),
                detail: format!("{model}, iOS {version}"),
                kind: DeviceKind::IosDevice,
                state: match text("/connectionProperties/tunnelState") {
                    Some("connected" | "disconnected") => DeviceState::Running,
                    _ => DeviceState::Unavailable,
                },
            })
        })
        .collect())
}

fn parse_adb_devices(output: &str) -> Vec<Device> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let id = fields.next()?;
            let state = match fields.next()? {
                "device" => DeviceState::Running,
                "offline" | "unauthorized" | "authorizing" => DeviceState::Unavailable,
                _ => return None,
            };
            let model = fields
                .find_map(|field| field.strip_prefix("model:"))
                .map(|model| model.replace('_', " "));
            let is_emulator = id.starts_with("emulator-");
            Some(Device {
                id: id.to_string(),
                name: model.unwrap_or_else(|| id.to_string()),
                detail: match (is_emulator, state) {
                    (true, _) => "Android emulator",
                    (false, DeviceState::Unavailable) => "Android, allow USB debugging",
                    (false, _) => "Android",
                }
                .to_string(),
                kind: if is_emulator {
                    DeviceKind::AndroidEmulator
                } else {
                    DeviceKind::AndroidDevice
                },
                state,
            })
        })
        .collect()
}

fn parse_avds(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        // The emulator mixes log lines such as `INFO | ...` into its standard output.
        .filter(|line| !line.is_empty() && !line.contains([' ', '|']))
        .map(str::to_string)
        .collect()
}

pub(crate) fn android_tool(directory: &str, name: &str) -> String {
    let executable = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .into_iter()
        .filter_map(|variable| std::env::var_os(variable).map(PathBuf::from))
        .chain(
            ["Library/Android/sdk", "Android/Sdk", "AppData/Local/Android/Sdk"]
                .map(|path| util::paths::home_dir().join(path)),
        )
        .map(|sdk| sdk.join(directory).join(&executable))
        .find(|path| path.is_file())
        .map_or(executable, |path| path.to_string_lossy().into_owned())
}

async fn adb(args: &[&str], executor: &BackgroundExecutor) -> Result<String> {
    run(
        &android_tool("platform-tools", "adb"),
        args,
        QUERY_TIMEOUT,
        executor,
    )
    .await
}

pub(crate) async fn run(
    program: &str,
    args: &[&str],
    timeout: Duration,
    executor: &BackgroundExecutor,
) -> Result<String> {
    let mut command = new_command(program);
    command.args(args).stdin(Stdio::null()).kill_on_drop(true);
    let output: Output = futures::select_biased! {
        output = command.output().fuse() => {
            output.with_context(|| format!("running {program}"))?
        }
        _ = executor.timer(timeout).fuse() => {
            return Err(anyhow!("{program} {} timed out", args.join(" ")));
        }
    };
    if !output.status.success() {
        bail!(
            "{program} {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn parses_ios_simulators_only() {
        let devices = parse_simulators(
            r#"{"devices":{
                "com.apple.CoreSimulator.SimRuntime.iOS-18-6":[{"udid":"A","name":"Old","state":"Shutdown"}],
                "com.apple.CoreSimulator.SimRuntime.iOS-26-4":[{"udid":"B","name":"New","state":"Booted"}],
                "com.apple.CoreSimulator.SimRuntime.watchOS-26-0":[{"udid":"C","name":"Watch","state":"Booted"}]
            }}"#,
        )
        .expect("valid output");
        assert_eq!(
            devices
                .iter()
                .map(|device| (device.id.as_str(), device.detail.as_str(), device.state))
                .collect::<Vec<_>>(),
            [
                ("B", "iOS 26.4 simulator", DeviceState::Running),
                ("A", "iOS 18.6 simulator", DeviceState::Off),
            ]
        );
    }

    #[test]
    fn uses_the_hardware_udid_for_physical_ios_devices() {
        let devices = parse_ios_devices(
            r#"{"result":{"devices":[{
                "identifier":"CORE-DEVICE-ID",
                "connectionProperties":{"tunnelState":"unavailable"},
                "deviceProperties":{"name":"Phone","osVersionNumber":"26.3"},
                "hardwareProperties":{"platform":"iOS","reality":"physical","marketingName":"iPhone 13 Pro","udid":"0000-UDID"}
            }]}}"#,
        )
        .expect("valid output");
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].id, "0000-UDID");
        assert_eq!(devices[0].detail, "iPhone 13 Pro, iOS 26.3");
        assert_eq!(devices[0].state, DeviceState::Unavailable);
    }

    #[test]
    fn parses_adb_devices() {
        let devices = parse_adb_devices(
            "* daemon started successfully\nList of devices attached\n\
             emulator-5554 device product:sdk model:sdk_gphone64 transport_id:1\n\
             R58M123 device usb:1-1 model:SM_G991B transport_id:2\n\
             R58M999 unauthorized usb:1-2 transport_id:3\n",
        );
        assert_eq!(
            devices
                .iter()
                .map(|device| (device.name.as_str(), device.kind, device.state))
                .collect::<Vec<_>>(),
            [
                ("sdk gphone64", DeviceKind::AndroidEmulator, DeviceState::Running),
                ("SM G991B", DeviceKind::AndroidDevice, DeviceState::Running),
                ("R58M999", DeviceKind::AndroidDevice, DeviceState::Unavailable),
            ]
        );
    }

    #[test]
    fn ignores_emulator_log_lines() {
        assert_eq!(
            parse_avds("INFO    | Storing crashdata in: /tmp\nPixel_9\nthravik-repro\n"),
            ["Pixel_9", "thravik-repro"]
        );
    }
}
