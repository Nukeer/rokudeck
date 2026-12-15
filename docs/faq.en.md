# Frequently asked questions

[🇧🇷 Português](faq.md) | 🇺🇸 English

Common problems and how to fix them. For how each screen works, see the [user guide](guide.md). If nothing here helps, open an [issue](https://github.com/Nukeer/rokudeck/issues) with the exported logs (see [How do I export the logs](#how-do-i-export-the-logs-to-report-a-problem)).

- [RokuDeck does not find my TV](#rokudeck-does-not-find-my-tv)
- [The TV shows “Limited access” or refuses commands](#the-tv-shows-limited-access-or-refuses-commands)
- [The “Turn on” button does not turn the TV on](#the-turn-on-button-does-not-turn-the-tv-on)
- [Windows says “Windows protected your PC”](#windows-says-windows-protected-your-pc)
- [My antivirus blocks or deletes RokuDeck](#my-antivirus-blocks-or-deletes-rokudeck)
- [Keyboard shortcuts do not work](#keyboard-shortcuts-do-not-work)
- [I have several TVs. How does RokuDeck handle that?](#i-have-several-tvs-how-does-rokudeck-handle-that)
- [Notifications do not show up](#notifications-do-not-show-up)
- [How do updates work?](#how-do-updates-work)
- [Where is my data? How do I start over?](#where-is-my-data-how-do-i-start-over)
- [How do I export the logs to report a problem?](#how-do-i-export-the-logs-to-report-a-problem)
- [I closed the window and RokuDeck is still running](#i-closed-the-window-and-rokudeck-is-still-running)
- [Does RokuDeck send my data anywhere?](#does-rokudeck-send-my-data-anywhere)

## RokuDeck does not find my TV

RokuDeck looks for Rokus in two ways at once: SSDP (a *multicast* announcement Rokus answer) and a scan of port 8060 on the local subnet (the 254 addresses of your `/24`). If the list stays empty (“No Roku found”), check in this order:

1. **The TV is on** and connected to the network (on the Roku: **Settings › Network › About**).
2. **Same network.** The PC and the TV must be on the same router and subnet. These do not work:
   - the router's **guest network**, which usually isolates devices;
   - **client isolation / AP isolation** turned on in the Wi-Fi;
   - PC and TV on different **VLANs** or subnets (e.g. the TV on a separate “IoT” network), unless the router forwards multicast (mDNS/SSDP) and allows port 8060 between them;
   - an active **VPN** on the PC, which may divert local network traffic.
3. **Windows Firewall.** On the first search, Windows asks whether RokuDeck may use the network: it must be allowed on **Private networks**. If you declined, open **Windows Security › Firewall & network protection › Allow an app through firewall** and tick RokuDeck under **Private**.
4. **Network profile.** If your network is set to **Public** in Windows, the private-network permission does not apply. In **Windows Settings › Network & internet › (your connection) › Network profile type**, choose **Private** (only on trusted networks, like your home).
5. **SSDP blocked.** Some routers, mesh systems and extenders filter multicast. The port 8060 scan still finds the TV if the PC and the TV are on the same `/24` (e.g. `192.168.0.x`). On larger networks (e.g. `/16`), only SSDP works.
6. **Search again.** Click **Search again** (the refresh button in the device list). The search takes a few seconds.

Still nothing? Check whether a phone on the same network finds the TV with the official Roku app. If it does not either, the problem is the network (or the TV), not the PC.

## The TV shows “Limited access” or refuses commands

On newer firmware, Roku blocks network control by default. When that happens, the TV's dot turns yellow (**Limited access**), the **Now** tab says the TV is blocking queries and commands may fail with “The TV refused the command (mobile app control is limited)”.

To allow it, on the TV itself, with the physical remote:

**Settings › System › Advanced system settings › Control by mobile apps › Permissive**

- **Permissive**: RokuDeck sees what is playing and sends commands. This is the recommended mode.
- **Limited**: the TV blocks status queries and some commands.
- **Disabled**: the TV accepts no commands over the network.

After changing it, click **Search again**. The option applies to every app that controls the TV over the local network, including the official Roku app.

## The “Turn on” button does not turn the TV on

A TV that is off does not answer the network; RokuDeck tries to wake it with **Wake-on-LAN** (a special packet sent on the local network) and then sends the power-on command. For it to work:

- **Fast TV start** enabled on the Roku: **Settings › System › Power › Fast TV start** (on some models, “network standby”). Without it, the TV's network card turns off with the TV. It uses a bit more power in standby.
- RokuDeck must have **seen the TV turned on at least once**, to store its MAC address.
- The PC and the TV must be on the **same network segment** (the packet does not cross routers or VLANs).
- **Over Wi-Fi**, some models do not wake up. If you can, use a network cable on the TV.

Roku players that are not TVs (Express, Stick, Ultra) usually stay in standby and do not need to be “turned on”; RokuDeck cannot turn off the TV they are plugged into.

## Windows says “Windows protected your PC”

That is SmartScreen. The RokuDeck installer is not digitally signed (Authenticode) yet, and SmartScreen warns about unsigned programs or programs with few downloads. To install, click **More info › Run anyway**.

The code is open and the installer is built by GitHub Actions from it. Signing is being prepared: see [assinatura.md](assinatura.md) (in Portuguese). You can also build it yourself (see [Development](../README.en.md#development)).

## My antivirus blocks or deletes RokuDeck

Programs without a digital signature are sometimes flagged by mistake (false positive), and the port 8060 scan on the local network may look like a “port scan” to some security suites (Kaspersky, for example).

- Download the installer **only** from the official [Releases](https://github.com/Nukeer/rokudeck/releases) page.
- Add RokuDeck to the antivirus exclusions (the executable lives in the folder chosen during installation; by default, under `%LOCALAPPDATA%`) and, if there is one, allow it in the antivirus network protection/firewall.
- If the antivirus has its own firewall, it may block discovery even with Windows Firewall allowing it: allow RokuDeck on local/trusted networks.
- Report the false positive to the antivirus vendor; it helps every user.

For developers: the `Access denied (os error 5)` error when building in release is the antivirus deleting Rust *build scripts*; the project already works around it (see [Development](../README.en.md#development)).

## Keyboard shortcuts do not work

**In the RokuDeck window** (arrows, `Enter`, `Space`, `H`, `M`…):

- A TV must be selected and responding.
- Keys do not reach the TV while the cursor is in a text field, while Settings or another panel is open, or when a keyboard-focused button uses the key (e.g. `Enter` on a button). Click an empty area of the window and try again.
- With **Typing mode** on, keys become text on the TV; `Esc` leaves the mode.

**Global shortcuts** (with the window minimized):

- They start **off**: turn them on in **Settings › Global shortcuts**.
- Each registered shortcut shows **Active**. If an error appears, another program already uses that combination: click **Record** and pick another one (with Ctrl, Alt or Win).
- Commands go to the TV selected in RokuDeck, and the app must be running (the tray is fine).

## I have several TVs. How does RokuDeck handle that?

- Every Roku found shows up in the list; the selected one receives the commands from the remote, the keyboard, global shortcuts and macros.
- Give them **nicknames** (e.g. “Living room”, “Bedroom”) and reorder the list so you do not mix them up; hide the ones that are not yours (e.g. a neighbor's on a shared network). See [The main window](guide.md#the-main-window).
- Schedules and parental control can apply to one TV or to **All TVs** (in parental control, each TV gets its own limit).
- One macro runs per TV at a time, but different TVs can run macros at the same time.

## Notifications do not show up

- Turn them on in **Settings › Windows notifications** and enable the kinds you want; use **Send test notification**.
- Check that Windows is not blocking them: **Windows Settings › System › Notifications** (RokuDeck must be allowed) and **Do not disturb** / Focus assist.
- Notifications are only sent while RokuDeck is running (the tray is fine).

## How do updates work?

On startup, RokuDeck checks the latest **published** release on GitHub and, if there is a new version, shows a notice with **Update** / **Later**. You can also check in **Settings › Updates › Check now** and install with **Download and install**. The package signature is verified before installing and the app restarts by itself; your settings are kept.

If the check fails, make sure you have internet access and that a proxy or firewall is not blocking `github.com`. You can also download the new installer from the [Releases](https://github.com/Nukeer/rokudeck/releases) page and install over the current version: no data is lost. To skip the check on startup, turn off **Check for updates on startup**.

## Where is my data? How do I start over?

Everything stays on your PC:

| Folder | Contents |
| --- | --- |
| `%APPDATA%\com.rokudeck.app` | `settings.json` (settings, rules, macros, API token), `known_devices.json` (known TVs, nicknames, MACs), `usage_history.json` (usage history), `parental_usage.json` (today's parental control usage), `sleep_timers.json` (active timers) |
| `%LOCALAPPDATA%\com.rokudeck.app\logs` | `rokudeck.log` and previous logs (up to ~2 MB each, the 5 most recent) |
| `%LOCALAPPDATA%\com.rokudeck.app` | WebView data, including favorites and the last TV used |

To start over: quit RokuDeck (**Quit** in the tray menu), delete the `%APPDATA%\com.rokudeck.app` and `%LOCALAPPDATA%\com.rokudeck.app` folders (paste the path into the Explorer address bar) and open the app again; the setup guide shows up again. To delete only part of it, use **Delete history** (Usage history), **Forget** (Devices) or **Show setup guide**. When uninstalling, the uninstaller offers to delete the app data too; if you leave that unticked, the folders stay.

## How do I export the logs to report a problem?

1. If the problem is intermittent, turn on **Settings › Diagnostics › Detailed logs** and reproduce it.
2. Click **Export logs**. A `RokuDeck-logs-YYYYMMDD-HHMM.zip` is created in the Downloads folder, with the logs, the settings (`settings.json`) and the known devices (MAC addresses masked).
3. Attach the `.zip` to an [issue](https://github.com/Nukeer/rokudeck/issues) and turn **Detailed logs** off.

> **Warning:** if you use the local API or MQTT, the `settings.json` inside the `.zip` contains the API token and the broker password. Before attaching it to a public issue, open the `.zip` and delete those values (the `token` and `password` fields), or generate a new token afterwards (**Generate new token**) and change the broker password. The log file itself never records these secrets.

**Open log folder** shows the files in Explorer, if you prefer to look first.

## I closed the window and RokuDeck is still running

That is on purpose: closing the window only hides RokuDeck in the tray, near the clock, so schedules, timers, parental control, notifications and global shortcuts keep working. Click the icon to open the window again, or use **Quit** in the icon's menu to exit.

## Does RokuDeck send my data anywhere?

No. There is no account, no ads and no telemetry. The app talks to the TVs on the local network, checks GitHub for updates (you can turn that off) and, only if you turn them on, connects to the MQTT broker you configure or opens the local API. Details in [Privacy](../README.en.md#privacy).
