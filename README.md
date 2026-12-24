# Noodle

**A friendly stretch-break companion for the Windows tray.** After half an hour at the screen, a small card appears in the corner and Toni the Rigatoni (or Sammy the Spaghetti) asks if you want a break. Say yes and he shows you what to do, with a countdown for every hold and a count for every repetition.

![A break from the question to the end](docs/images/break.webp)

- **Nothing starts by itself.** The card asks first. Start, snooze, or ignore it and it leaves.
- **Stays out of the way.** It never takes the keyboard, sits in a corner of the screen you are using, and waits while a full-screen app, a presentation or a call is running.
- **Light.** Between breaks it is a tray icon and a timer. The browser engine that draws the card runs only while a window is open.
- **Private.** No account, no telemetry, nothing loaded from the internet.
- **English and Arabic**, light and dark.

![The card in English and Arabic, light and dark](docs/images/cards.webp)

## Install

Run `Noodle_2.0.0_x64-setup.exe`. It installs for your user only and needs no administrator rights. Noodle needs Windows 10 or 11; if the WebView2 Runtime is missing (it comes with Windows 11), the installer fetches it from Microsoft.

Coming from version 1: your settings, history and own exercises are brought over the first time you start version 2, if version 1 was set to start with Windows. Otherwise only the history is. After that you can delete the old folder.

Noodle starts with Windows; you can switch that off in Settings. While it is on, Windows checks every five minutes that Noodle still runs and starts it again if something ended it. **Quit** in the tray menu is respected until you next sign in or start Noodle yourself. `noodle.log` says when and why it started and ended.

Uninstall it like any other program in Windows Settings. Your settings and history stay unless you tick **Delete the application data**.

## Use

Click the tray icon for the menu: what Noodle is waiting for, **Take a break now**, pause for an hour or until tomorrow, and **Settings**. Starting Noodle a second time also opens Settings.

![Settings: schedule, exercises, history and characters](docs/images/settings.webp)

In Settings you choose:

- **Schedule:** the time between breaks, work hours, what counts as being away, and whether Noodle waits for calls and full-screen apps.
- **Exercises:** the length of a break, how often it is a walk, which exercises you want and in which order. Breaks take turns through the list, so they differ.
- **Look and sound:** language, theme, the corner of the screen and the chimes.
- **Characters:** Toni or Sammy, with all their moves.
- **History:** the last seven days and your streak.

During an exercise the big text says what to do now, and the ring counts the seconds or repetitions. A soft chime tells you when to change sides, so you can look away from the screen. **?** shows the instructions, and you can pause, go back or skip at any time. Locking the computer pauses the break.

Your files are in `%APPDATA%\noodle`:

| File | Content |
|---|---|
| `settings.json` | Everything from Settings |
| `exercises.json` | The exercises. [Edit them or add your own](docs/EXERCISES.md) |
| `history.json` | Breaks per day |
| `noodle.log` | What happened, for when something goes wrong |

## Local API

Other programs on your computer can talk to Noodle at `http://127.0.0.1:47321`. Web pages cannot: requests with an `Origin` header or another `Host` are refused.

| Request | Effect |
|---|---|
| `POST /show` | Shows a break card now |
| `POST /start` | Shows one after 20 seconds, unless the last break was less than 25 minutes ago |
| `POST /stop` | Cancels a waiting `/start` |
| `GET /status` | `{ open, pending, kind, screenTime, activeMin, state }` |

```powershell
Invoke-RestMethod -Method Post http://127.0.0.1:47321/show
```

The port and both times are under `api` in `settings.json`.

## Claude Code

Noodle can offer a stretch while Claude Code is working. Merge the `hooks` block from `hooks/settings-snippet.json` (in `%LOCALAPPDATA%\Noodle`) into `~/.claude/settings.json` and replace `<you>` with your Windows user name. Sending a prompt calls `/start`; when Claude finishes first, `/stop` cancels it. The hook needs Node.js, prints nothing and ends within half a second, whether Noodle runs or not.

## Development

| Folder | Content |
|---|---|
| `crates/noodle-core` | All decisions: schedule, session, settings, history, exercises. No Windows code; its tests run anywhere |
| `src-tauri` | The Windows program: tray, windows, sensors, local API, installer |
| `ui` | The pages and the mascot. Everything in here is packed into the program |
| `docs/PROTOCOL.md` | How the two sides talk |

```sh
npm ci
cargo test -p noodle-core      # the engine
npm test                       # mascot and pages (needs: npx playwright install chromium)
npm run screenshots            # the pictures in this file (needs ffmpeg)
npm run build                  # the installer, on Windows
cargo test -p noodle --release --test smoke -- --nocapture   # drives the real program, on Windows
src-tauri/tests/installed.ps1 <setup.exe>   # installs, uses and uninstalls it; for a test machine only
```
