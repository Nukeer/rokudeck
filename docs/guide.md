# RokuDeck user guide

[🇧🇷 Português](guia.md) | 🇺🇸 English

This guide walks through RokuDeck screen by screen, using the names shown in the app (with the interface in English). If something does not work, see the [FAQ](faq.en.md).

- [First launch: setup guide](#first-launch-setup-guide)
- [The main window](#the-main-window)
- [Now](#now) · [Apps](#apps) · [Search & Links](#search--links) · [Channels](#channels) · [Macros](#macros) · [Usage](#usage)
- [Turned-off TV and Wake-on-LAN](#turned-off-tv-and-wake-on-lan)
- [Settings](#settings)
- [Tray, startup and updates](#tray-startup-and-updates)
- [Accessibility](#accessibility)
- [Limitations](#limitations)

## First launch: setup guide

On first launch, the **Setup guide** takes five steps. You can **Skip** at any time and see it again later in **Settings › Setup guide › Show setup guide**.

1. **Welcome to RokuDeck**: pick the language.
2. **Same network**: the PC and the TV must be on the same router. On the first search, **Windows Firewall** asks whether RokuDeck may use the network: check **Private networks** and click **Allow**.
3. **Set up the TV**: on the Roku, open **Settings › System › Advanced system settings › Control by mobile apps** and choose **Permissive**.
4. **Find TVs**: lists the Rokus found and tells whether each one is **Ready** or has limited access. **Search again** repeats the search.
5. **All set!**: tips about shortcuts, the tray and settings.

| Same network and firewall | Set up the TV | Find TVs |
| --- | --- | --- |
| ![Setup guide step 2](img/en/onboarding-network.png) | ![Setup guide step 3](img/en/onboarding-tv.png) | ![Setup guide step 4](img/en/onboarding-find.png) |

## The main window

The window has three columns: the **device list** on the left, the **tabs** in the middle and the **remote control** on the right.

In the device list:

- Each Roku that answered shows its open app and progress. The colored dot shows its state: green (**Responding**), yellow (**Limited access**, see the [FAQ](faq.en.md#the-tv-shows-limited-access-or-refuses-commands)) or red (**No response**).
- The refresh button (**Search again**) searches the network again; the gear opens **Settings**.
- **Off / not on the network** lists TVs seen before that did not answer now (see [Turned-off TV and Wake-on-LAN](#turned-off-tv-and-wake-on-lan)).
- Hover a device to **Rename** it (pencil; `Enter` saves, `Esc` cancels, **Restore original name** goes back to the TV's name), drag the grip to reorder (or `Alt+↑/↓` with the device focused) and **Hide** it (e.g. a neighbor's TV on a shared network). **Show hidden (N)**, at the bottom of the list, brings hidden ones back.

RokuDeck remembers the last TV you used and selects it the next time it opens. The selected device is refreshed every second; the others every 5 seconds.

## Now

![Now tab with live TV and the remote control](img/en/now-dark.png)

The **Now** tab shows what the selected TV is doing: app in use, state (**Playing**, **Paused**, **Loading**), progress bar, elapsed and remaining time. On **Live TV** (antenna), it shows the channel, program, description, content rating and **Signal** quality.

**Remote control.** Directional pad, OK, **Back**, **Home**, **Instant replay**, **Options (\*)**, media, volume, **Search** and **Find remote** (makes the physical remote beep, on models that support it). The power button toggles on/off; the small arrow next to it (**More power options**) has separate **Turn on** and **Turn off**. Roku TVs also get **Channel +/-** and inputs (**Antenna**, **HDMI 1** to **4**, **AV**). Arrows, rewind/fast forward and volume repeat while the button or key is held down.

**Send text.** Type in the field and click **Send** to send the text to the TV's search. With **Typing mode** on, every key goes straight to the TV (`Esc` leaves the mode).

**Sleep timer.** The clock button, next to the power state, opens the **Sleep timer**: pick 15, 30, 45, 60 or 90 min, **Other time (minutes)** or **When the video ends**. While it runs, you see the time left, **Cancel** and **+15 min**. The action (turn off or go home) and the warning are set in [Settings › Sleep timer](#sleep-timer). Timers survive closing and reopening the app, but a timer that expires while the app is closed does not fire afterwards.

### Keyboard shortcuts

With the window focused, the keyboard becomes a remote. The **Shortcuts** button, above the tabs, shows the list.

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
| `I` | Options (\*) |

Keys do not reach the TV while the cursor is in a text field, while a panel is open, or when a keyboard-focused control uses the key (e.g. `Enter` on a button, arrows on the tabs). To control the TV with RokuDeck minimized, use [Global shortcuts](#global-shortcuts).

## Apps

![Apps tab with the grid of installed apps](img/en/apps.png)

**Installed apps** shows the grid with the TV's app icons. One click opens the app.

## Search & Links

![Search & Links tab](img/en/search-links.png)

- **Search on the TV**: opens the Roku search already filled in, across **All apps** or in the app picked in **Open in**. With **Open directly in the app**, it skips the results screen.
- **Open link**: paste a YouTube link (`watch`, `youtu.be`, Shorts, lives or embed) and click **Open** to play the video on the TV. **Save to favorites** keeps the link.
- **Favorites**: saved links and content from any app. In **Add**, fill in the name, app, **Media type** and **Content ID (contentId)**.

## Channels

![Channels tab with the antenna channel list](img/en/channels.png)

Roku TVs only. **TV channels** lists the antenna channels, with a filter by number or name and an **On air** mark on the tuned channel. One click tunes in. **Show hidden** includes the channels hidden on the TV and **Refresh list** reloads the list. If there are no channels, run a channel scan on the TV (**Settings › TV inputs › Antenna TV**).

## Turned-off TV and Wake-on-LAN

![Turned-off TV with the Turn on button](img/en/offline.png)

TVs RokuDeck has seen before but that did not answer now are listed under **Off / not on the network**. The **Turn on** button sends the Wake-on-LAN signal and tries to power the TV on. For it to work:

- the app must have seen the TV turned on at least once (to store its MAC address);
- **Fast TV start** (or network standby) must be enabled in **Settings › System › Power** on the Roku;
- the PC and the TV must be on the same network segment; over Wi-Fi, some models do not wake up.

## Macros

![Macros tab with three saved macros](img/en/macros.png)

The tab shows up after you turn on **Settings › Key macros**. A macro is a sequence of steps (**Key**, **Text**, **Open app**, **Channel**, **Wait** and **Search**) run with one click on the selected TV.

- **New macro** opens the editor: name it, adjust the **Delay between steps (ms)** and add steps (up to 50).
- **Record** uses RokuDeck itself: use the remote, apps, channels and text as usual; each command goes to the TV and becomes a step, and long pauses become **Wait** steps. **Stop and edit** opens the editor with the result.
- **Run** (▶) plays the macro on the selected TV; while it runs you see the progress and **Cancel**. One macro runs per TV at a time, and RokuDeck must stay open until it ends.

A macro can also be **scheduled** (the **Run macro** action in [Schedules](#schedules)) and get a **global shortcut** (the **Macros** list in [Global shortcuts](#global-shortcuts)).

## Usage

![Usage tab with the daily chart and the app ranking](img/en/usage.png)

The tab shows up after you turn on **Settings › Usage history**. Pick the period (**Last 7 days**, **Last 30 days** or a month) and the TV (or **All TVs**) to see:

- **Total time**, **Daily average**, **Top app** and how much of the time was **Playing**;
- **Usage per day**: bars stacked by app, with a tooltip on hover or focus; **Show as table** shows the same data as a table;
- **Most used apps**: the ranking for the period.

Time only counts with an app open (the home screen, the screensaver and a TV with its screen off do not count) and only while RokuDeck is running (the tray is fine).

## Settings

![Settings: Language, Appearance and Devices](img/en/settings.png)

The gear in the device list opens **Settings**. Each section is a card; those with a switch in the corner turn the feature on and off (almost all start off, except the sleep timer). `Esc` closes the panel.

### Language

English or Portuguese, for the interface, messages and the tray menu. With **Automatic**, the app follows the Windows language. The change applies immediately.

### Appearance

Theme **System** (follows Windows live, title bar included), **Dark** or **Light**.

![Now tab in the light theme](img/en/now-light.png)

### Devices

Nickname, order and **Hidden** for each known device. Hiding only removes the device from the list and pickers: schedules, notifications and parental control still apply to it. **Forget** (trash can) removes the device from the known devices, with its nickname and order; if it is still on the network, it comes back on the next search.

### Windows notifications

Windows alerts even with RokuDeck in the tray. Under **Notify when**, each kind has its own switch:

- **A TV turns on or off** (checked every 30 seconds; “turned off” only after two readings in a row);
- **A new program starts on live TV** (every minute);
- **Sleep timer** and **Parental control limit**;
- **A schedule fails** (with the **Also when it succeeds** option);
- **A macro started by a global shortcut finishes**.

**Send test notification** checks that alerts show up. Clicking a notification brings RokuDeck to the front.

### Sleep timer

Sets the timer's **Action** (**Turn off** or **Go to the home screen**) and **Warn before** (no warning, 30 seconds, 1, 2 or 5 minutes). On Roku players that are not TVs (Express, Stick…), “Turn off” may only put the player in standby. The timer itself is started from the [Now](#now) tab.

### Parental control

![Settings: Parental control](img/en/settings-parental.png)

Daily time limit per app. In **Add rule**, pick the TV (or **All TVs**, where each TV gets its own limit), the app and the **Minutes per day**. When the limit runs out, RokuDeck takes the app off the screen (**When the limit is reached**: **Go to the home screen** or **Turn the TV off**). **The day starts at** sets when usage resets; **Usage today** shows the usage and has **Reset today's usage**.

Parental control only works while RokuDeck is running (the tray is fine) and the PC is on: turn on **Start with Windows**.

### Real time (ECP-2)

Experimental. RokuDeck opens a WebSocket connection to each device and gets app, playback and power changes instantly. While connected, the selected TV is polled only every 5 seconds; without a connection the app goes back to normal polling by itself. **Connections** shows each device's state, and a “real time” badge appears in the list. Read-only: no commands go through this connection. Details in [ecp2.md](ecp2.md) (in Portuguese).

### Usage history

**Record TV usage** turns on the [Usage](#usage) tab. **Keep for** sets how long to keep it (30, 90, 180 days or 1 year). **Export CSV** saves the whole history to the Downloads folder; **Delete history** deletes everything. The data stays on this PC only.

### Schedules

![Settings: Schedules](img/en/settings-schedules.png)

Turns on, turns off, goes Home, opens an app, tunes a channel or runs a macro at set times. In **Add schedule**, pick the TV (or **All TVs**), the **Time**, the **Days** (presets **Every day**, **Weekdays**, **Weekend**) and the **Action**. Each schedule has **Test now**; **Next runs** and **History** are listed below.

- It only runs while RokuDeck is running and the PC is on. Times missed while the PC is off or asleep are not run afterwards (there is only a grace period of about 2 minutes when waking from sleep).
- To turn on the TV and open an app, create two schedules one minute apart, or schedule a macro with the whole sequence.

### Global shortcuts

Off by default: turn on the section's switch. Control the TV from the keyboard in any program, with RokuDeck minimized or in the tray. Commands go to the TV selected in RokuDeck, and each registered shortcut shows **Active**. To change a combination, click **Record** and press the keys (Ctrl, Alt or Win required); **Restore defaults** brings back the originals.

| Action | Default shortcut |
| --- | --- |
| Play/pause | `Ctrl+Alt+Space` |
| Volume up / down | `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown` |
| Mute | `Ctrl+Alt+End` |
| Rewind / Instant replay / Fast forward | `Ctrl+Alt+F7` / `F8` / `F9` |
| Home | `Ctrl+Alt+Home` |
| Back | `Ctrl+Alt+Backspace` |
| Power on/off | none |
| Show RokuDeck | `Ctrl+Alt+F10` |

With macros turned on, the **Macros** list lets you give each macro a shortcut.

### Start with Windows

Opens RokuDeck when you sign in to Windows; with **Start minimized in the tray**, without showing the window. Recommended if you use parental control, timers, schedules, macros or global shortcuts, which only work while the app is running.

### Key macros

Turns on the [Macros](#macros) tab and shows how many macros are saved.

### Local API (HTTP) and MQTT / Home Assistant

![Settings: Local API and MQTT](img/en/settings-integrations.png)

- **Local API (HTTP)**: an HTTP/JSON API on `127.0.0.1:8765` for scripts and automation. Every route requires the **Access token (Authorization: Bearer)**, which you can **Show**, **Copy** or replace with **Generate new token**. **Accept connections from the local network** opens the API to other devices (unencrypted HTTP: trusted networks only).
- **MQTT / Home Assistant**: with **Connect to the broker**, each TV's state is published to the broker and commands arrive on topics. With **Home Assistant discovery**, the TVs show up in Home Assistant with the current app, whether they are on, a switch and remote buttons. **Test connection** checks the broker.

Routes, topics and examples in [api.md](api.md#english).

### Updates

**Check for updates on startup** (on by default), the **Current version**, **Check now** and, when a new version exists, **Download and install** with a progress bar. The app verifies the package signature and restarts by itself.

### Diagnostics

**Detailed logs** records more detail (use it only while investigating a problem). **Open log folder** shows the folder in Explorer. **Export logs** creates a `.zip` in the Downloads folder with the logs, settings and known devices, to attach to an issue. MAC addresses and secrets (local API token, MQTT user name and password) are masked; still, take a quick look before attaching it to a public issue ([details](faq.en.md#how-do-i-export-the-logs-to-report-a-problem)).

### Setup guide

**Show setup guide** opens the [first-launch guide](#first-launch-setup-guide) again.

## Tray, startup and updates

- Closing the window only hides RokuDeck in the **tray**, near the clock. The icon tooltip shows what is playing (e.g. `Living room — Netflix ▶ 42:10 / 1:17:50 left`). To exit, use **Quit** in the icon's menu.
- On startup, the app looks for a new version on GitHub and shows an unobtrusive notice with **Update** / **Later**.

## Accessibility

- Full keyboard navigation: `Tab`, arrows in the tabs and segmented controls, `Esc` closes panels and returns focus to what opened them.
- Always-visible focus, accessible names on icon-only buttons and announcements read by screen readers.
- WCAG AA contrast in both themes and reduced animations when Windows asks for less motion.

## Limitations

RokuDeck uses Roku's External Control Protocol (ECP), which has limits:

- **No screen image**: no capture or mirroring. The preview is information only (app, state, time).
- **Content title**: ECP almost never reports the movie or episode name; only on live TV (program name) or when the app exposes it.
- **Duration**: some apps (e.g. Netflix) do not report it, so there is no remaining time or full progress bar.
- **Volume**: you can raise, lower and mute it, but not read the current level.
- **Control by mobile apps**: on newer firmware, Roku blocks queries and commands by default; choose **Permissive** (see the [FAQ](faq.en.md#the-tv-shows-limited-access-or-refuses-commands)).
