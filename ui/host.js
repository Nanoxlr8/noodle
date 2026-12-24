// The page's side of docs/PROTOCOL.md: the only file that knows how to talk to the host.
const { core, webviewWindow } = window.__TAURI__;
const page = webviewWindow.getCurrentWebviewWindow();
const invoke = (command, args) => core.invoke(command, args);

const BEAT_MS = 1000;

const report = error => invoke('page_error', { message: String(error?.stack ?? error) });
window.addEventListener('error', event => report(event.error ?? event.message));
window.addEventListener('unhandledrejection', event => report(event.reason));
// The browser's own menu (Back, Reload, Print) makes no sense here, except on text.
window.addEventListener('contextmenu', event => {
  if (!event.target.closest?.('input, textarea')) event.preventDefault();
});

// Calls `draw` for the newest state only, however the first answer and later events overtake each other.
async function follow(event, command, draw) {
  let rev = 0;
  const take = state => {
    if (!state || state.rev <= rev) return;
    rev = state.rev;
    draw(state);
  };
  await page.listen(event, ({ payload }) => take(payload));
  take(await invoke(command));
  return rev > 0;
}

// Resolves once what was just drawn has reached the screen.
const painted = () => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)));

/**
 * Connects the card. `draw(snapshot)` runs for the first snapshot and after every change. Each snapshot
 * also gets `receivedAt`, for elapsed().
 * Returns act(type, extra), which reports a click on the snapshot that is on screen: act('start'), act('snooze', { minutes: 10 }).
 */
export async function connectCard(draw) {
  let current;
  const isOpen = await follow('snapshot', 'card_connect', snapshot => {
    current = { ...snapshot, receivedAt: performance.now() };
    draw(current);
  });
  if (isOpen) {
    await painted();
    await invoke('card_painted');
    setInterval(() => invoke('card_beat'), BEAT_MS);
  }
  return (type, extra) => invoke('card_intent', { intent: { sessionId: current.sessionId, stepId: current.stepId, type, ...extra } });
}

/** Milliseconds into the current exercise right now. */
export function elapsed({ step, receivedAt }) {
  return Math.min(step.totalMs, step.elapsedMs + (step.ticking ? performance.now() - receivedAt : 0));
}

/** The phase at this time: { phase, index, passed, left, moving }, with times in milliseconds. */
export function phaseAt(step, ms) {
  let start = 0;
  for (const [index, phase] of step.phases.entries()) {
    const length = phase.moveMs + phase.holdMs;
    if (ms < start + length || index === step.phases.length - 1) {
      const passed = Math.min(ms - start, length);
      return { phase, index, passed, left: length - passed, moving: passed < phase.moveMs };
    }
    start += length;
  }
}

/** Connects the Settings window. `draw(view)` runs for the first view and after every change. */
export async function connectSettings(draw) {
  await follow('settings', 'settings_get', draw);
  await painted();
  await invoke('settings_painted');
  return {
    /** A partial change such as { intervalMin: 45 }. Rejects with a reason if a value is not allowed. */
    set: patch => invoke('settings_set', { patch }),
    startWithWindows: on => invoke('settings_start_with_windows', { on }),
    /** 'takeBreak', 'pauseHour', 'pauseUntilTomorrow', 'resume', 'openFolder' or 'restoreExercises'. */
    run: task => invoke('settings_do', { task }),
    history: days => invoke('history_get', { days })
  };
}
