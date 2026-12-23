<img src="crates/zed/resources/app-icon.png" width="96" alt="Asteriden icon">

# Asteriden

A fast, light IDE for Flutter, web and React Native. It works like Android Studio, with a fraction of the memory.

## Download

[Download the latest version](https://bitbucket.org/igsolutions/asteriden-releases/downloads/) for Macs with Apple
Silicon (M1 or later). Open the disk image and drag Asteriden into Applications.

The app looks for new versions by itself and installs them when you ask, in **Settings → Updates**.

## What it does

- **Devices**: iOS simulators, Android emulators, connected phones and Chrome in one panel.
- **Instant save**: ⌘S reloads the running app on the device.
- **DevTools**: inspect a running Flutter app without leaving the editor.
- **Large projects**: finds the modules of a project and works with them together.
- **Git**: three-way conflict resolution, and the history of a file or a selection.
- **Familiar**: the shortcuts and tool windows of Android Studio.
- **Aura theme**: follows the light or dark appearance of the Mac.

## Development

You need Xcode and [rustup](https://rustup.rs), which picks the right Rust version by itself.

```sh
script/run
```

| Document | Content |
| --- | --- |
| [CLAUDE.md](CLAUDE.md) | Architecture and rules of the project |
| [DESIGN.md](DESIGN.md) | Colours, spacing and components |
| [shipyard.yaml](shipyard.yaml) | Builds and releases |

## Releases

Shipyard builds the app at every push:

| Branch | Result |
| --- | --- |
| `preview` | A disk image to try, on the page of the build |
| `release` | A signed and notarized version, published as an update for everyone |

## License

GPL-3.0-or-later, with some parts under Apache-2.0. See [LICENSE-GPL](LICENSE-GPL), [LICENSE-APACHE](LICENSE-APACHE)
and [NOTICE.md](NOTICE.md).
