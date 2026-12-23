# Your own exercises

Noodle reads `%APPDATA%\noodle\exercises.json`. Open the folder from Settings, edit the file, save. The next break uses it; no restart needed. A mistake costs only the entry it is in: the others keep working, and Settings says what is wrong. "Restore exercises" brings the original list back and keeps yours as `exercises.backup.json`.

As long as you have not changed the file, an update of Noodle may bring new exercises.

## Short form

One pose, held for a while.

```json
{
  "id": "calf",
  "title": "Calf stretch",
  "help": "Push the wall, heel on the floor.",
  "pose": "idle",
  "duration_sec": 30,
  "how_to": ["Stand facing a wall.", "Step one foot back.", "Lean in and hold."]
}
```

## Full form

A list of phases. The mascot, the big text, the countdown and the sound all follow it.

```json
{
  "id": "side_bend",
  "area": "back",
  "optional": true,
  "title": { "en": "Side bend", "ar": "ميل جانبي" },
  "help": "Reach over, keep both feet flat.",
  "phases": [
    { "pose": "idle", "move": 1, "hold": 2, "cue": "Stand tall" },
    { "reps": 4, "chime": "end", "phases": [
      { "pose": "neckRight", "move": 1.5, "hold": 5, "cue": "Reach right" },
      { "pose": "neckLeft", "move": 1.5, "hold": 5, "cue": "Reach left" }
    ] }
  ]
}
```

| Key | Meaning |
|---|---|
| `id` | Unique, up to 40 characters |
| `title` | Up to 60 characters. Every text is either one string, or `{ "en": ..., "ar": ... }` |
| `help` | One line, up to 160 characters |
| `how_to` | Optional steps |
| `area` | `neck`, `shoulders`, `chest`, `back`, `wrists`, `eyes`, `walk` or `body`. An exercise with `walk` is a walk break |
| `optional` | `true` leaves it off until you switch it on in Settings |
| `phases` | Up to 200, counting repetitions |

| In a phase | Meaning |
|---|---|
| `pose` | See below |
| `move`, `hold` | Seconds to get into the pose, then seconds in it |
| `cue` | What to do now, up to 60 characters. Short is better |
| `chime` | `switch` or `end`, played when the phase ends |

`{ "reps": 10, "phases": [...] }` repeats its phases, up to 50 times. An exercise takes between 5 seconds and 15 minutes.

**Poses:** `idle`, `wave`, `walk`, `rollBack`, `rollForward`, `celebrate`, `sleepy`, `peek`, `neckRight`, `neckLeft`, `tuckStart`, `tuckIn`, `doorStart`, `doorLean`, `seatStart`, `seatArch`, `lookFar`, `wristRight`, `wristLeft`, `trapLeft`, `trapRight`, `twistStart`, `twistLeft`, `twistRight`. The mascot is your mirror: `neckRight` leans to your right.
