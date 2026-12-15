<p align="center">
  <a href="README.md">🇧🇷 Português</a> | 🇺🇸 English
</p>

<p align="center">
  <img src="src-tauri/icons/128x128.png" width="96" height="96" alt="RokuDeck icon">
</p>

<h1 align="center">RokuDeck</h1>

<p align="center">
  Monitor and control the Roku TVs and players on your local network, right from your PC.
</p>

<p align="center">
  <a href="https://github.com/Nukeer/rokudeck/actions/workflows/ci.yml"><img src="https://github.com/Nukeer/rokudeck/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT License"></a>
</p>

RokuDeck is a Windows desktop app that finds the Roku devices on your network by itself, shows what each one is playing and offers a full remote control with keyboard support, search, YouTube links and over-the-air TV channels.

![“Now” tab: preview of what is playing and the remote control](docs/screenshots/agora.png)

| Search & Links | Channels (Roku TV) | TV turned off (Wake-on-LAN) |
| --- | --- | --- |
| ![Search & Links tab](docs/screenshots/buscar-links.png) | ![Channels tab](docs/screenshots/canais.png) | ![TV turned off](docs/screenshots/offline.png) |

The screenshots show the interface in Portuguese; the app is also available in English.

## Features

- **Automatic discovery**: SSDP (`roku:ecp`) on every network interface, in parallel with a scan of port 8060 on the local /24 subnet. No need to type an IP.
- **Several TVs at once**: the side list shows each device with its open app and progress; the selected one is refreshed every second and the others every 5 s.
- **Preview of what is on**: app in use, state (playing, paused, loading), progress bar, elapsed and remaining time. On live TV, it shows the channel, program name, description, rating and signal quality.
- **Full remote control**: directional pad, OK, back, home, replay, options (*), media, volume, power (with separate on and off options), search and “find remote”. Roku TVs also get channel +/- and input selection (Antenna, HDMI 1 to 4, AV).
- **Hold to repeat**: arrows, rewind/fast forward and volume repeat while the button or key is held down.
- **Keyboard shortcuts** (active when focus is not in a text field, in an open dialog/popover or on a keyboard-focused control where the key has its own meaning, such as `Enter`/`Space` on a button or the arrows on the tabs; the rule lives in `src/lib/keys.ts`):

  | Key | Action |
  | --- | --- |
  | `←` `↑` `→` `↓` | Directional pad |
  | `Enter` | OK |
  | `Backspace` / `Esc` | Back |
  | `H` | Home |
  | `Space` | Play/pause |
  | `,` / `.` | Rewind / fast forward |
  | `+` (or `=`) / `-` | Volume |
  | `M` | Mute |
  | `R` | Instant replay |
  | `I` | Options (*) |

- **Light, dark or system theme**: in **Settings › Appearance**; “System” follows Windows live, title bar included.
- **Accessibility**: full keyboard navigation (`Tab`, arrows in the tabs and segmented controls, `Esc` closes panels and returns focus to what opened them), always-visible focus, accessible names on icon-only buttons, announcements read by screen readers, WCAG AA contrast in both themes and reduced animations when Windows asks for less motion.
- **Sending text**: a field to send text to the TV search and a **typing mode** that forwards every key you type to the TV (`Esc` leaves the mode).
- **Apps**: grid with the installed apps and their icons; one click opens the app.
- **Global search**: opens the Roku search already filled in, across all apps or in a specific app (with an option to open the content directly).
- **YouTube links and favorites**: paste a link (`youtube.com/watch`, `youtu.be`, Shorts, lives, embed etc.) to open the video on the TV. Links and content from any app (by `contentId` and media type) can be saved as favorites.
- **TV channels (Roku TV)**: list of antenna channels with a filter, optional hidden channels and an indication of the channel on air; one click tunes in.
- **Wake-on-LAN**: TVs seen before show up under “Off / not on the network” with a **Turn on** button, which sends the *magic packet* and tries `PowerOn`.
- **Schedules**: in **Settings › Schedules**, turn on (Wake-on-LAN + `PowerOn`), turn off, go Home, open an app, tune a channel (Roku TV) or **run a macro** at set times, picking the weekdays (“Every day”, “Weekdays”, “Weekend” presets) and one TV or “All TVs”. Each schedule has **Test now**; the section shows the next runs and the history, and a failure shows up as a notice. It only runs while RokuDeck is running (it can stay in the tray; turn on “Start with Windows”): times missed while the PC is off or asleep are not run afterwards (there is only a ~2 min grace period when waking from sleep). To turn on the TV and open an app, create two schedules one minute apart or schedule a macro with the whole sequence (if the macro is deleted, the section warns and the run fails with a clear message).
- **System tray**: closing the window only hides it in the tray; the icon tooltip shows what is playing (e.g. `Living room — Netflix ▶ 42:10 / 1:17:50 left`). “Quit” in the tray menu exits the app.
- **Remembers the last TV** used and selects it the next time the app opens.
- **Nicknames, order and hidden devices**: hover a device in the sidebar to **Rename** it (pencil; also in the panel title; `Enter` saves, `Esc` cancels, "Restore original name" goes back to the TV's name), drag the grip to reorder (or `Alt+↑/↓` with the device focused) and **Hide** it (e.g. a neighbor's TV on a shared network; "Show hidden (N)" at the bottom of the list). The nickname is used everywhere in the app, in notifications and in the tray tooltip. Hiding only affects the list and pickers: schedules, notifications and parental controls still apply. **Settings › Devices** edits all of this and can **Forget** a device (if it is still on the network, it comes back on the next search).
- **First-run setup guide**: on first launch, a short guide helps you pick the language, allow RokuDeck through Windows Firewall (private networks), set the TV to **Control by mobile apps › Permissive** and find the TVs on the network. You can see it again in **Settings › Setup guide**.
- **Portuguese or English**: in **Settings** (gear icon in the sidebar), choose the language of the interface, messages and tray menu. In **Automatic** mode (the default), the app follows the Windows language: Portuguese for any Portuguese variant and English for everything else. The change applies immediately, no restart needed.
- **Key macros** (off by default; turn on in **Settings › Key macros**): sequences of steps — keys, text, open app, tune channel, wait and search — run with one click on the selected TV, with a configurable delay between steps, progress and a cancel button. In the **Macros** tab, build a macro step by step, or click **Record** and use RokuDeck's remote, apps, channels and text as usual: each command goes to the TV and becomes a step (long pauses become "Wait" steps); when you stop, the editor opens so you can name and tweak it. One macro per TV at a time; RokuDeck must stay open until it ends. A macro can also be **scheduled** (the "Run macro" schedule action) and bound to a **global shortcut** (in **Settings › Global shortcuts**, "Macros" list; it runs on the selected TV; deleting the macro removes its shortcut).
- **Windows notifications** (off by default): in **Settings › Windows notifications**, alerts when a TV turns on or off (checked every 30 s; "turned off" only after two readings in a row, to ignore Wi-Fi drops, and nothing is reported when the app starts), when a new program starts on the tuned live TV channel (every minute), for the sleep timer (warning and firing) when parental control hits a limit, when a **schedule** fails (automatic runs only; "Also when it succeeds" option) and when a **macro started by a global shortcut** finishes (off by default). Each kind has its own switch, and there is a **Send test notification** button. Clicking the notification brings RokuDeck to the front (while the toast is on screen; not from the Action Center). Only works while the app is open (it can stay in the tray).
- **Usage history** (off by default; turn it on in **Settings › Usage history**): records how long each app is open on each TV (the home screen and the screensaver do not count, nor does a TV with its screen off) and how much of that time was playing. The **Usage** tab shows, for the last 7 or 30 days or a calendar month, total time, daily average, top app, a stacked bar chart per day (tooltip on hover or focus, plus **Show as table**) and the app ranking, filterable by TV. You can choose how many days to keep (30 to 365), **Export CSV** (saved to Downloads) and **Delete history**. The data stays on this PC only (`usage_history.json`) and is never sent to the internet; time is only recorded while RokuDeck is open (it can stay in the tray).
- **Real time (ECP-2, experimental)** (off by default): in **Settings › Real time (ECP-2)**, RokuDeck opens a WebSocket connection to each device and gets app, playback and power changes from the TV instantly, instead of only asking every second. While connected, the selected device is polled only every ~5 s as a safety net; without a connection it goes back to normal polling by itself. A "real time" badge in the list shows each device's state. Read-only: no commands go through this connection. ECP-2 is the (undocumented by Roku) protocol of the official mobile app and may change with a TV update; details and sources in [docs/ecp2.md](docs/ecp2.md) (in Portuguese).
- **Home automation integration** (off by default): in **Settings › Local API (HTTP)**, an HTTP/JSON API on `127.0.0.1:8765` protected by a token (list TVs, read their state, send keys, launch apps, power on/off and run macros); in **Settings › MQTT / Home Assistant**, each TV's state is published to an MQTT broker, commands are received on topics and, with *discovery*, the TVs show up in Home Assistant (current app, power, a switch and remote buttons). Routes, topics and `curl` examples in [docs/api.md](docs/api.md).
- **Automatic updates**: on startup the app checks GitHub for a new version in the background and shows an unobtrusive notice with **Update** / **Later**. In **Settings › Updates** you can turn off the startup check, see the current version, **Check now** and **Download and install** with a progress bar. The package signature is verified before installing and the app restarts by itself.

## Limitations

RokuDeck uses Roku's [External Control Protocol (ECP)](https://developer.roku.com/docs/developer-program/dev-tools/external-control-api.md), which has limits:

- **No screen image**: there is no screen capture or video mirroring. The “preview” is information only (app, state, time).
- **Content title**: ECP usually does not report the name of the movie or episode. The title only appears on live TV (program name) or when the app, rarely, exposes it.
- **Duration**: some apps (e.g. Netflix) do not report the duration, so there is no remaining time or full progress bar.
- **Volume**: you can turn it up, down and mute, but not read the current level.
- **Control by mobile apps**: on newer firmware Roku blocks queries and commands by default. If the app warns that the TV refused the command, open **Settings › System › Advanced system settings › Control by mobile apps** on the Roku and choose **Permissive**.
- **Wake-on-LAN**:
  - the app must have seen the TV turned on at least once (to store its MAC address);
  - **Fast TV start** (or network standby) must be enabled in **Settings › System › Power**;
  - the PC and the TV must be on the same network segment;
  - over Wi-Fi it may not work on some models.

## Installation

1. Download the installer (`RokuDeck_x.y.z_x64-setup.exe`) from the [Releases](https://github.com/Nukeer/rokudeck/releases) page.
2. Run the installer.

The executable is not digitally signed, so Windows SmartScreen may show “Windows protected your PC”. Click **More info › Run anyway**. If you prefer, build it yourself from source (see below).

On first run, Windows may ask for network permission for the app: it is required for discovery (SSDP/UDP) and Wake-on-LAN.

Once installed, RokuDeck **updates itself**: new versions arrive through the app (notice on startup or **Settings › Updates**), with no need to download the installer again. The app reads the `latest.json` of the latest **published** release on that page.

### Logs & diagnostics

The app writes a log to `%LOCALAPPDATA%\com.rokudeck.app\logs\rokudeck.log` (up to ~2 MB per file, keeping the 5 most recent), including interface errors and panics. To report a problem, open **Settings › Diagnostics** and click **Export logs**: it creates a `RokuDeck-logs-YYYYMMDD-HHMM.zip` in your Downloads folder (logs, settings and known devices, with MAC addresses masked) to attach to the issue. Turn on **Detailed logs** only while reproducing the problem. **Open log folder** shows the folder in Explorer.

## Development

### Prerequisites

- [Node.js](https://nodejs.org/) LTS (22.18 or newer to run the links test without transpiling)
- Stable [Rust](https://rustup.rs/) (1.92 or newer)
- [Microsoft WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), which already ships with Windows 11
- The [Tauri dependencies for Windows](https://v2.tauri.app/start/prerequisites/) (Visual Studio Build Tools with C++)

### Commands

```sh
npm install            # frontend dependencies and the Tauri CLI
npm run tauri dev      # app in development mode (reloads on save)
npm run tauri build    # builds the NSIS installer in src-tauri/target/release/bundle/nsis/
```

`npm run tauri build` also produces the signed updater artifacts (`bundle.createUpdaterArtifacts`), so it needs the private key (see [Cutting a release](#cutting-a-release)). Without it, build only the installer with:

```sh
npm run tauri build -- --config "{\"bundle\":{\"createUpdaterArtifacts\":false}}"
```

`npm run dev` alone starts only the frontend at http://localhost:1420. Outside Tauri, the app uses **mock data** (two online devices and one TV turned off), handy for working on the interface without a Roku on the network. In this mode the settings are kept in `localStorage` and “Automatic” follows the browser language.

### Tests

```sh
npm run check                      # svelte-check + TypeScript
node --test src/lib/links.test.mjs # YouTube link parser
node --test src/lib/macro-steps.test.mjs # macro recording and validation
cd src-tauri && cargo test         # Rust backend (XML parsing, validation, SSDP, WOL, settings, i18n)
```

There is also a manual discovery test against the real network, ignored by default: `cargo test discover_live -- --ignored --nocapture`.

### Notifications in development

Windows identifies each notification by the app that sent it (AUMID). The installed app (NSIS) has that identity and notifications show as **RokuDeck**, with its icon. Running from `target/debug` or `target/release` (`npm run tauri dev`) there is no registered identity: the plugin uses PowerShell's, so they show as **Windows PowerShell**, without the icon. Test with the installer to check the final look.

### Antivirus and `build-override`

Some antivirus products (Kaspersky, for example) deleted the *build scripts* compiled in release mode right after linking, as a false positive, and the build failed with `Access denied (os error 5)`. That is why `src-tauri/Cargo.toml` has:

```toml
[profile.release.build-override]
debug = true
```

Compiling the build scripts with debug information avoids the problem and does not change the final executable.

### Cutting a release

1. Bump the version in all three places (`package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, plus the lockfiles) with one command:

   ```sh
   npm run version:bump -- 0.2.0
   ```

   The same command regenerates [`CHANGELOG.md`](CHANGELOG.md) (in Portuguese) with [git-cliff](https://git-cliff.org) (config in `cliff.toml`), grouping the commits since the last tag under the new version. That is why commits follow [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`… with the issue's `(#N)`). To only refresh the changelog: `npm run changelog`.

2. Commit and create the `vX.Y.Z` tag (same version):

   ```sh
   git commit -am "chore: versão 0.2.0"
   git tag v0.2.0
   git push origin main v0.2.0
   ```

3. The **Release** workflow (`.github/workflows/release.yml`) builds, signs the updater artifacts and creates a **draft** release, with release notes generated by git-cliff from the commits, and with the installer (`RokuDeck_X.Y.Z_x64-setup.exe`), its signature (`.sig`), the standalone executable and `latest.json`.
4. Review the draft and click **Publish release**. **Only then** do users get the update: the app queries `https://github.com/Nukeer/rokudeck/releases/latest/download/latest.json`, which always points to the latest **published** release (drafts and pre-releases are ignored).

**Update signing key.** The app only installs updates signed with the project's private key; the matching public key is in `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). The private key lives **outside the repository**: on the maintainer's machine (`~/.tauri/rokudeck.key`) and in the `TAURI_SIGNING_PRIVATE_KEY` GitHub secret (no password, empty `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`). **Keep a backup of it**: if it is lost, installed versions can no longer update (a new key would have to be generated and users would reinstall manually). Never commit the private key. For a local signed build, set `TAURI_SIGNING_PRIVATE_KEY` (key path or content) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""` only for the build command.

## How it works

```mermaid
flowchart LR
  UI["Frontend<br/>Svelte 5 + TypeScript"] -- "invoke()" --> CMD["Tauri commands<br/>(commands.rs)"]
  CMD --> ECP["ECP client<br/>(ecp.rs)"]
  CMD --> DISC["Discovery<br/>(discovery.rs)"]
  CMD --> WOL["Wake-on-LAN<br/>(wol.rs)"]
  CMD --> KNOWN["Known devices<br/>(known.rs)"]
  UI -- "invoke() + settings-changed event" --> SET["Settings<br/>(settings.rs)"]
  ECP -- "HTTP :8060" --> ROKU[("Roku")]
  DISC -- "SSDP 239.255.255.250:1900<br/>+ TCP scan :8060" --> ROKU
  WOL -- "UDP broadcast :9 / :7" --> ROKU
  KNOWN --> FILE[("known_devices.json")]
  SET --> SFILE[("settings.json")]
```

- The **frontend** (Svelte 5, Tailwind v4) keeps its state in `stores.svelte.ts`, polls the status periodically and calls the backend with `invoke()`.
- The Rust **backend** exposes Tauri commands that validate their inputs and talk to the Roku over ECP (HTTP on port 8060, XML responses).
- **Discovery** combines SSDP and the TCP scan and removes duplicates by serial number.
- **Known devices** (name, model, last IP and MACs) are stored in `known_devices.json` in the app data folder, to show TVs that are off and wake them with Wake-on-LAN.
- **Settings** (for now, the language) are stored in `settings.json` in the same folder. The backend is the source of truth: the frontend reads them with `get_settings`, changes them with `update_settings` (a JSON *patch* that is merged and validated) and follows the `settings-changed` event. The texts live in `src/lib/i18n/` (frontend) and `src-tauri/src/i18n.rs` (error messages and tray).
- Active **sleep timers** are stored in `sleep_timers.json` and come back when the app reopens (a timer that runs out while the app is closed is not fired afterwards; the interface tells you once). **Parental control usage** is stored in `parental_usage.json`, also saved when the app exits (Quit, Windows shutdown or sign-out).
- The **usage history** is stored in `usage_history.json` (day → TV → app → seconds and playing seconds), saved at most every ~60 s and when the app exits; days past the chosen retention are deleted.
- Favorites and the last TV used are kept in the WebView `localStorage`.

### Project structure

```
rokudeck/
├── src/                    # frontend
│   ├── App.svelte          # layout, tabs and keyboard shortcuts
│   └── lib/
│       ├── api.ts          # backend calls (and mock data outside Tauri)
│       ├── stores.svelte.ts# state, polling, favorites
│       ├── settings.svelte.ts # settings (mirror of the backend)
│       ├── i18n/           # pt-BR and en dictionaries, t() and tn()
│       ├── links.ts        # YouTube link parser
│       └── components/     # remote control, preview, apps, search, channels...
│           └── settings/   # Settings screen (one section per file)
├── src-tauri/              # Rust backend
│   ├── src/
│   │   ├── lib.rs          # startup and command registration
│   │   ├── commands.rs     # commands exposed to the frontend
│   │   ├── settings.rs     # settings (settings.json) and settings-changed event
│   │   ├── i18n.rs         # messages in Portuguese and English
│   │   ├── tray.rs         # tray icon and menu
│   │   ├── updater.rs      # automatic updates (GitHub Releases)
│   │   ├── diagnostics.rs  # file log, panics and log export (.zip)
│   │   ├── notifications.rs # Windows notifications and monitor (TV power, program)
│   │   ├── storage.rs      # JSON files in the data folder (atomic writes)
│   │   ├── ecp.rs          # ECP client, validation and XML parsing
│   │   ├── ecp2.rs         # real time via ECP-2 (WebSocket, experimental; see docs/ecp2.md)
│   │   ├── discovery.rs    # SSDP + port 8060 scan
│   │   ├── known.rs        # known devices (known_devices.json)
│   │   ├── macros.rs       # key macros (validation and execution)
│   │   ├── schedules.rs    # schedules (turn on/off, open an app/channel at set times)
│   │   ├── history.rs      # usage history (time per day, TV and app; CSV)
│   │   └── wol.rs          # Wake-on-LAN
│   ├── icons/
│   └── tauri.conf.json
└── docs/screenshots/
```

## Security and privacy

- TV control stays entirely on the **local network**: the app has no account and no telemetry. The only external connection is the update check on GitHub (`latest.json` and, when updating, the installer), which can be turned off in **Settings › Updates**. The downloaded installer's signature is verified with the public key embedded in the app before installing.
- The backend **validates everything that comes from the interface** before building a URL: the IP must be a valid IPv4, keys come from a closed list, app IDs, channels, media types and `contentId` have restricted format and length, and search terms are encoded. This way the interface cannot make the app access arbitrary addresses.
- The MAC addresses used for Wake-on-LAN stay in the backend and in the local `known_devices.json` file.
- The **usage history** (off by default) lives only in the local `usage_history.json` file and never leaves the PC; the CSV is only created when you click **Export CSV**.
- The **local API** and **MQTT** are off by default. The API only listens on `127.0.0.1` unless you turn on local network access (unencrypted HTTP: trusted networks only); every route requires the token (`Authorization: Bearer`, compared in constant time), repeated authentication failures block the IP for a minute and requests from web pages in a browser (`Origin`) are refused, with no CORS. Commands received over the API or MQTT go through the same validation as the interface. The token and the MQTT password are stored in `settings.json` on this PC (not encrypted) and never go to the logs.

## Legal notice

RokuDeck is an independent, unofficial project. It is not affiliated with, sponsored or endorsed by Roku, Inc. “Roku” is a registered trademark of Roku, Inc.

## License

[MIT](LICENSE) © 2026 Nukeer
