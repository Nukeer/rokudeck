<p align="center">
  <a href="README.md">🇧🇷 Português</a> | 🇺🇸 English
</p>

<p align="center">
  <img src="src-tauri/icons/128x128.png" width="96" height="96" alt="RokuDeck icon">
</p>

<h1 align="center">RokuDeck</h1>

<p align="center">
  Control and keep an eye on the Roku TVs and players on your network, right from your Windows PC.
</p>

<p align="center">
  <a href="https://github.com/Nukeer/rokudeck/actions/workflows/ci.yml"><img src="https://github.com/Nukeer/rokudeck/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/Nukeer/rokudeck/releases/latest"><img src="https://img.shields.io/github/v/release/Nukeer/rokudeck?label=release" alt="Latest release"></a>
  <a href="https://github.com/Nukeer/rokudeck/releases"><img src="https://img.shields.io/github/downloads/Nukeer/rokudeck/total?label=downloads" alt="Downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT license"></a>
</p>

RokuDeck finds the Rokus on your local network by itself, shows what each one is playing and turns your computer into a full remote: keyboard, apps, search, YouTube links, antenna channels, macros, schedules and more. No account, no cloud.

![“Now” tab: what is on in the living room and the remote control](docs/img/en/now-dark.png)

## Features

**Control and “Now”**
- Automatic discovery of the Rokus on your network, no IP to type; several TVs at once.
- Preview of what is on: app, state, progress and, on live TV, channel, program and signal.
- Full remote (with channel and inputs on Roku TVs), keyboard shortcuts, text sending and typing mode.
- Installed apps, global search, YouTube links, favorites and antenna channels.
- Turn on over the network (Wake-on-LAN) the TVs RokuDeck already knows.

**Automation**
- **Schedules**: turn on, turn off, open an app, tune a channel or run a macro at set times.
- **Macros**: sequences of keys, text, apps and waits, built step by step or recorded.
- **Global shortcuts**: control the TV from the keyboard with RokuDeck minimized.
- **Sleep timer**: after some time or when the video ends.

**Family**
- **Parental control**: daily time limit per app and per TV.

**Data**
- **Usage history**: time per app and per TV, with a chart, a ranking and CSV export.

**Integrations**
- **Local API (HTTP)** with a token and **MQTT / Home Assistant** with discovery ([docs/api.md](docs/api.md#english)).
- **Windows notifications**: TV on/off, new program, timer, limit, schedule.

**Personalization**
- Nicknames, order and hidden devices; light, dark or system theme; English or Portuguese.
- Lives in the tray, starts with Windows and updates itself.

**Real time (experimental)**
- TV events pushed instantly over ECP-2 instead of polling every second ([docs/ecp2.md](docs/ecp2.md), in Portuguese).

All of this is explained screen by screen in the **[user guide](docs/guide.md)**.

| Apps | Macros | Usage |
| --- | --- | --- |
| ![Apps tab](docs/img/en/apps.png) | ![Macros tab](docs/img/en/macros.png) | ![Usage tab](docs/img/en/usage.png) |

## Download and install

1. Download the `RokuDeck_x.y.z_x64-setup.exe` installer from the [Releases](https://github.com/Nukeer/rokudeck/releases/latest) page.
2. Run it. On first launch, a setup guide gets everything ready.

> **SmartScreen warning.** The installer is not digitally signed (Authenticode) yet, so Windows may show “Windows protected your PC”. Click **More info › Run anyway**. Signing is being prepared: see the [Code signing policy](#code-signing-policy) and [docs/assinatura.md](docs/assinatura.md) (in Portuguese). You can also build it from source (see [Development](#development)).

Once installed, RokuDeck **updates itself**: new versions arrive through the app, and the package signature is checked before installing.

## Requirements and TV setup

- Windows 10 or 11 (64-bit) with WebView2, which ships with Windows 11.
- The PC and the Roku on the **same local network** (same router; avoid the guest network).
- On the Roku: **Settings › System › Advanced system settings › Control by mobile apps › Permissive**. With “Limited”, the TV refuses status queries and some commands.
- On Windows: when the Firewall asks, allow RokuDeck on **Private networks**. Without it, the search cannot find the TV.
- To turn the TV on over the network: enable **Settings › System › Power › Fast TV start** on the Roku.

Something not working? The **[FAQ](docs/faq.en.md)** covers TV not found, limited access, Wake-on-LAN, SmartScreen, antivirus, logs and more.

## Privacy

RokuDeck has no account, no ads and no telemetry. Settings, devices, history and logs stay on this PC only (`%APPDATA%\com.rokudeck.app` and `%LOCALAPPDATA%\com.rokudeck.app`). The network connections it makes are:

- **Roku TVs on the local network**: discovery (SSDP and a port 8060 scan), commands and queries over ECP (HTTP on port 8060), Wake-on-LAN and, if turned on, real time (ECP-2).
- **GitHub**: update checks (the latest release's `latest.json`) and the installer download when updating. You can turn it off in **Settings › Updates**.
- **Optional, off by default**: the MQTT broker you configure and the local API, which only listens on `127.0.0.1` unless you open it to the local network.

The backend validates everything coming from the interface, the API and MQTT before talking to the TV. The logs never record the API token or the MQTT credentials, and the `.zip` from **Settings › Diagnostics › Export logs** has MAC addresses and those secrets masked. API security details in [docs/api.md](docs/api.md#english).

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org)

Signing is being set up: current releases are not signed yet.

- Committers and reviewers: [Nukeer](https://github.com/Nukeer)
- Approvers: [Nukeer](https://github.com/Nukeer)

Binaries are built from source by GitHub Actions ([.github/workflows/release.yml](.github/workflows/release.yml)) on GitHub-hosted runners, and every signing request is approved manually.

Privacy policy (see also [Privacy](#privacy)): This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. The only automatic connection is the update check against GitHub releases, which can be turned off in **Settings › Updates**. Everything else is the Roku TVs on the local network and the optional MQTT broker and local API that the user configures.

## Limitations

RokuDeck uses Roku's [External Control Protocol (ECP)](https://developer.roku.com/docs/developer-program/dev-tools/external-control-api.md) and inherits its limits: no screen image or mirroring; the movie or episode title is almost never reported (only on live TV); some apps (e.g. Netflix) do not report the duration; volume can be changed but not read.

## Development

**Stack:** [Tauri 2](https://v2.tauri.app/) (Rust backend) + [Svelte 5](https://svelte.dev/) with TypeScript and Tailwind CSS v4.

**Prerequisites:** [Node.js](https://nodejs.org/) LTS (22.18+), stable [Rust](https://rustup.rs/) (1.92+), [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) and the [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/) (Visual Studio Build Tools with C++).

```sh
npm install            # frontend dependencies and the Tauri CLI
npm run tauri dev      # app in development mode (reloads on save)
npm run dev            # frontend only, at http://localhost:1420, with mock data
npm run tauri build    # NSIS installer in src-tauri/target/release/bundle/nsis/
```

- **Mock mode:** outside Tauri (`npm run dev`), the app uses fake devices (“Sala”, “Quarto” and the turned-off “Escritório”) and keeps settings in `localStorage`. The documentation screenshots come from this mode, with `node scripts/docs-screenshots.mjs en` (and `pt-BR`) and headless Edge.
- **Building without the updater key:** `npm run tauri build` also produces the signed updater artifacts and needs the private key. Without it: `npm run tauri build -- --config "{\"bundle\":{\"createUpdaterArtifacts\":false}}"`.
- **Antivirus:** some (e.g. Kaspersky) delete Rust *build scripts* as a false positive (`Access denied (os error 5)`); that is why `src-tauri/Cargo.toml` builds them with `debug = true` under `[profile.release.build-override]`.
- **Notifications in development** show up as “Windows PowerShell”; in the installed app, as RokuDeck.

### Tests

```sh
npm run check                         # svelte-check + TypeScript
node --test "src/lib/*.test.mjs"      # frontend tests (links, macros, keys, devices...)
cd src-tauri && cargo test            # Rust backend (ECP, SSDP, WOL, settings, i18n...)
node scripts/check-links.mjs          # relative links and images in the .md files
```

End-to-end tests (the real app against a fake ECP server, never touching real TVs) are described in [e2e/README.md](e2e/README.md) (in Portuguese). There is also a manual discovery test on the real network: `cargo test discover_live -- --ignored --nocapture`.

### How it works

```mermaid
flowchart LR
  UI["Frontend<br/>Svelte 5 + TypeScript"] -- "invoke() + events" --> CMD["Tauri commands<br/>(Rust)"]
  CMD --> ECP["ECP client"] -- "HTTP :8060" --> ROKU[("Roku")]
  CMD --> DISC["Discovery"] -- "SSDP + :8060 scan" --> ROKU
  CMD --> WOL["Wake-on-LAN"] -- "UDP broadcast :9 / :7" --> ROKU
  CMD --> FILES[("JSON in the data folder")]
  CMD --> INT["Local API / MQTT"]
```

The frontend holds the state and polls the TVs; the Rust backend validates input, talks to the Roku over ECP and is the source of truth for settings (`settings.json`, with the `settings-changed` event). Strings live in `src/lib/i18n/` (interface) and `src-tauri/src/i18n.rs` (errors and tray).

### Release

1. `npm run version:bump -- X.Y.Z` updates the version everywhere and regenerates [CHANGELOG.md](CHANGELOG.md) (in Portuguese) with [git-cliff](https://git-cliff.org) from the commits ([Conventional Commits](https://www.conventionalcommits.org/), with the issue's `(#N)`).
2. Commit, tag `vX.Y.Z` and push: the **Release** workflow builds, signs the updater artifacts and creates a **draft** release with the release notes.
3. Review it and click **Publish release**: only then do installed apps get the update (`releases/latest/download/latest.json`).

The updater's private key lives outside the repository (on the maintainer's PC and in the `TAURI_SIGNING_PRIVATE_KEY` secret); the public key is in `src-tauri/tauri.conf.json`. Without it, installed versions can no longer update: keep a backup. Publishing to winget is described in [docs/winget.md](docs/winget.md) (in Portuguese).

## Disclaimer

RokuDeck is an independent, unofficial project. It is not affiliated with, sponsored or endorsed by Roku, Inc. “Roku” is a registered trademark of Roku, Inc.

## License

[MIT](LICENSE) © 2026 Nukeer
