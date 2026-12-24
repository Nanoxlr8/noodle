# Host and pages

Noodle's host (Rust) decides everything: when a break is due, which exercise runs, when a step ends. A page draws what the host sends and reports clicks. It keeps no state of its own, so it can be closed, crash or be replaced at any moment.

`ui/host.js` is the page's side of this protocol. Pages use its functions; the rest of this file says what they mean. Real examples of every message are in [`protocol/`](protocol), written by the engine itself and checked by `cargo test -p noodle-core`.

| Page | Window | Life |
|---|---|---|
| `card.html` | 408 x 104 (reminder) or 408 x 216 (exercise, done), no frame, never focused | Created for a break, destroyed after it |
| `settings.html` | 780 x 640, resizable, at least 560 x 480 | Created when opened, gone when closed |

Everything in `ui/` is packed into the program, so tests and tools live in `tests/`. There, `tests/server.mjs` serves the pages with the program's security policy, and `?mock` after a page puts the pretend host `tests/ui/mock.js` in front of it.

## Rules for pages

- **Report the first frame.** The window stays invisible until the page calls `card_painted`. `connectCard` does it after the first `draw` has reached the screen. If that takes more than 30 s, or `draw` throws, the host replaces the window once, then gives up quietly.
- **Stay alive.** The card reports every second (`card_beat`, also done by `connectCard`). After 5 s of silence the host replaces it and the exercise goes on where it was.
- **Never end a step.** When the countdown reaches zero, wait: the next snapshot comes from the host.
- **Draw the snapshot, not the difference.** Each one is complete and replaces the one before. A higher `rev` is newer.
- **Fill the window.** The host sets the size and rounds the corners. Do not draw a shadow or a round card; use the same background as the window: `#FFFDFA` light, `#211C1A` dark.
- **No keyboard on the card.** It never has the focus.
- **Nothing from outside.** The content security policy allows only the program's own files. Inline `<script>`, inline `<style>` and `style="..."` in HTML are blocked; setting `element.style.x` from a script works.
- Follow `prefers-reduced-motion`. The host fades the window itself, and does so without animation when Windows animations are off.

## Card

```js
import { connectCard, elapsed, phaseAt } from './host.js';
const act = await connectCard(snapshot => { /* draw it */ });
```

### Snapshot

Event `snapshot`, and the answer to `card_connect` (`null` if this card is no longer wanted).

| Field | Meaning |
|---|---|
| `rev`, `now` | Number of the snapshot, and the host's clock in ms when it was made |
| `sessionId`, `stepId` | Go back with every click. `act` adds them |
| `kind` | `stretch` or `walk` |
| `look` | `lang` (`en`, `ar`), `dir` (`ltr`, `rtl`), `theme` (`light`, `dark`), `mascot` (`toni`, `sammy`) |
| `sound` | Whether to play chimes |
| `corner`, `size` | Where the card is and its size in CSS pixels |
| `steps[]` | One per exercise: `id`, `title`, `area`, `seconds`, `mark` (`todo`, `done`, `skipped`) |
| `state` | `nudge`, `running`, `paused` or `done`; it decides which fields follow |

| `state` | Extra fields |
|---|---|
| `nudge` | `screenMin` (active minutes; 0 when a script asked for the break), `routineSec`, `snoozeMin` (the button), `snoozeOptions` (the menu) |
| `running` | `step` |
| `paused` | `step`, `by`: `user`, or `away` when the computer was locked or asleep |
| `done` | `seconds`, `exercises`, `today` (breaks taken today), `streak` (days). Closes by itself after 4 s |

`step` holds `index` (place in `steps`), `id`, `area`, `title`, `help`, `howTo[]`, `elapsedMs`, `totalMs`, `ticking` and `phases[]`. All texts are already in the right language.

`area` is `neck`, `shoulders`, `chest`, `back`, `wrists`, `eyes`, `walk` or `body`: the keys of `STAGE` in `ui/mascot/characters.js`.

### Timeline

`phases` is the one list that drives the mascot, the cue, the countdown and the sound:

| Field | Meaning |
|---|---|
| `pose` | A name from `POSE_NAMES` in `ui/mascot/mascot.js` |
| `moveMs`, `holdMs` | Time to get into the pose, then time in it |
| `cue` | What to do now. The biggest text on the card |
| `rep`, `reps` | Repetition and total, or 0 and 0. Show "3/10" instead of seconds |
| `chime` | `switch`, `end` or `null`. Play it when the phase **ends**, if `sound` is on |

- `elapsed(snapshot)` gives the current position in ms. While `ticking` is false it stands still.
- `phaseAt(step, ms)` gives `{ phase, index, passed, left, moving }`.
- For the mascot: `play({ pose: phase.pose, move: phase.moveMs / 1000 })` when `stepId` or `index` changes; `pause()` and `resume()` with `ticking`; `setTime(passed)` when a page connects in the middle of a step.
- The last chime belongs to the end of the step, which is when the host sends the next snapshot. Play it when that snapshot arrives with a new `stepId` and the old step was not skipped (its `mark` is `done`).

### Clicks

`act(type, extra)` sends `card_intent` with `{ sessionId, stepId, type, ... }`.

| `type` | Works in | Effect |
|---|---|---|
| `start` | `nudge` | Begins the first exercise |
| `snooze`, `{ minutes }` | `nudge` | Reminds again after 5, 10 or 30 minutes |
| `pause` / `resume` | `running` / `paused` | Stops and continues the clock. A pause of 10 minutes ends the break |
| `next` | `running`, `paused` | Next exercise. Counts as done if at least half of it was done |
| `previous` | `running`, `paused` | Exercise before this one, or this one from its start |
| `stop` | any | The close button |
| `engage` | `nudge` | The pointer is on the card: it stays at least 15 s more, 90 s in all. Without it a reminder leaves after 25 s |

The host ignores a click that names an older step, and any click within 0.4 s after the card changed, so a double click never skips two exercises. There is no answer to a click; if it did something, a snapshot follows.

## Settings

```js
import { connectSettings } from './host.js';
const host = await connectSettings(view => { /* draw it */ });
```

### View

Event `settings`, and the answer to `settings_get`. A new one arrives after every change and when the status changes.

| Field | Meaning |
|---|---|
| `rev`, `version`, `look` | As above; `version` is the program's |
| `settings` | All settings, see below |
| `startWithWindows` | Read from Windows each time, so it is always true to life |
| `firstRun` | True until Settings has been closed once. A good place for a welcome |
| `exercises[]` | `id`, `title`, `area`, `pose` (to picture it with), `seconds`, `on`, in the user's order |
| `status` | What Noodle is doing, see below |
| `notices[]` | Things the user should know, see below |

| Call | Effect |
|---|---|
| `host.set(patch)` | Changes some settings: `{ intervalMin: 45 }`, `{ workHours: { enabled: true } }`, `{ exercises: { doorway: true } }`. Rejects with a reason if a value is not allowed, and then changes nothing |
| `host.startWithWindows(on)` | |
| `host.run(task)` | `takeBreak`, `pauseHour`, `pauseUntilTomorrow`, `resume`, `openFolder` (the data folder), `restoreExercises` (the bundled ones; the user's file is kept as `exercises.backup.json`) |
| `host.history(days)` | `{ streak, today, days[] }`, oldest day first. A day has `completed`, `partial`, `skipped`, `missed`, `seconds`; in `days` also `date` and `weekday` (0 is Sunday) |

### Settings values

| Key | Default | Allowed |
|---|---|---|
| `reminders` | `true` | |
| `intervalMin` | 30 | 5 to 240 active minutes |
| `idleResetMin` | 5 | 1 to 60. Being away this long counts as a break |
| `routineMin` | 3 | 1, 3, 5 |
| `walkEvery` | 4 | 0 to 20. Every Nth break is a walk; 0 is never |
| `snoozeMin` | 10 | 5, 10, 30 |
| `language` | `system` | `system`, `en`, `ar` |
| `theme` | `system` | `system`, `light`, `dark` |
| `mascot` | `toni` | `toni`, `sammy` |
| `corner` | `bottomRight` | `bottomRight`, `bottomLeft`, `topRight`, `topLeft` |
| `sound`, `smartPause` | `true` | `smartPause` waits during full screen, presentations and calls |
| `workHours` | off, `09:00` to `18:00`, all days | `enabled`, `start`, `end`, `days` (0 is Sunday). The end may be after midnight |
| `exercises` | `{}` | `{ id: true or false }`. Others follow their own default |
| `exerciseOrder` | `[]` | Exercise ids in the order you want them. Others follow in the order of the file |
| `api` | 47321, 20, 25 | `port` 1024 to 65535, `startDelaySec` 0 to 3600, `cooldownMin` 0 to 1440 |

### Status

`status.state` is `break`, `paused` (`until`, local time), `off`, `empty` (every exercise is off), `outsideHours` (`until`), `waiting` (`reason`: `fullscreen`, `presentation`, `call`), `snoozed` (`minutes`) or `counting` (`minutes` to the next break).

### Notices

| `type` | Fields | Meaning |
|---|---|---|
| `fileReset` | `file`, `kept` | A damaged file was set aside as `kept`; defaults are in use |
| `settingsReset` | `keys[]` | These saved values were impossible |
| `exercisesUnreadable` | `reason` | `exercises.json` has a typo; the bundled exercises are in use |
| `exercisesSkipped` | `problems[]` with `entry`, `reason` | These entries were left out |
| `cardFailed` | | The last card could not be drawn, twice |
| `saveFailed` | `file`, `reason` | |
| `portInUse` | `port` | Another program has the port of the local API |

## Commands

`host.js` is the only place that uses these names: `card_connect`, `card_painted`, `card_beat`, `card_intent { intent }`, `settings_get`, `settings_painted`, `settings_set { patch }`, `settings_start_with_windows { on }`, `settings_do { task }`, `history_get { days }`, `page_error { message }`. The host checks which window a command comes from. Errors in a page end up in `%APPDATA%\noodle\noodle.log`.
