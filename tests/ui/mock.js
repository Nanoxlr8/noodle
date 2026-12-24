// A pretend host for the pages in a normal browser. It follows docs/PROTOCOL.md closely enough to click through a whole
// break and to change every setting. The address bar chooses what to show, for example
//   card.html?mock&state=running&only=neck_side,eyes&at=5000&lang=ar&theme=dark&mascot=sammy
//   settings.html?mock&lang=ar&days=full
const data = await (await fetch('mock.json')).json();
const query = new URLSearchParams(location.search);
const listeners = {}, calls = [];
const now = () => performance.now();
const lang = () => (settings.language === 'system' ? 'en' : settings.language);
const say = text => (typeof text === 'string' ? text : text[lang()]);

const settings = data.settings.settings;
settings.language = query.get('lang') ?? 'system';
settings.theme = query.get('theme') ?? 'system';
settings.mascot = query.get('mascot') ?? 'toni';
const look = () => ({ lang: lang(), dir: lang() === 'ar' ? 'rtl' : 'ltr', theme: settings.theme === 'dark' ? 'dark' : 'light', mascot: settings.mascot });
let rev = 0;

/* ---------- card ---------- */

const flat = list => list.flatMap(p => (p.reps
  ? Array.from({ length: p.reps }, (_, i) => flat(p.phases).map((q, j, all) => ({ ...q, rep: i + 1, reps: p.reps, chime: i + 1 === p.reps && j === all.length - 1 ? p.chime ?? null : null }))).flat()
  : [{ pose: p.pose, moveMs: p.move * 1000, holdMs: p.hold * 1000, cue: p.cue, rep: 0, reps: 0, chime: p.chime ?? null }]));
const length = phases => phases.reduce((sum, p) => sum + p.moveMs + p.holdMs, 0);
const only = (query.get('only') ?? 'neck_side,shoulder_rolls,thoracic,wrist,eyes').split(',');
const routine = only.map(id => data.exercises.find(e => e.id === id)).map(e => ({ ...e, phases: flat(e.phases), mark: 'todo' }));
const text = key => query.get(key) ?? undefined; // Longer texts than the ones we ship: title=, cue=, help=

const session = { state: query.get('state') ?? 'nudge', by: query.get('by') ?? 'user', index: Number(query.get('index') ?? 0), stepId: 1, passed: Number(query.get('at') ?? 0), since: now(), changed: -1e9, end: 0 };
if (session.state === 'done') session.index = routine.length;
routine.slice(0, session.index).forEach(e => { e.mark = 'done'; });

const position = () => session.passed + (session.state === 'running' ? now() - session.since : 0);

function snapshot() {
  const { state, index, stepId } = session, exercise = routine[index];
  const common = {
    rev: ++rev, now: now(), sessionId: 1, stepId, kind: only.join() === 'walk' ? 'walk' : 'stretch', look: look(), sound: settings.sound, corner: 'bottomRight',
    size: { width: 408, height: state === 'nudge' ? 104 : 216 }, state,
    steps: routine.map(e => ({ id: e.id, area: e.area, title: text('title') ?? say(e.title), seconds: length(e.phases) / 1000, mark: e.mark }))
  };
  if (state === 'nudge') return { ...common, screenMin: Number(query.get('screen') ?? 48), routineSec: 178, snoozeMin: 10, snoozeOptions: [5, 10, 30] };
  if (state === 'done') return { ...common, seconds: 178, exercises: routine.filter(e => e.mark === 'done').length, today: Number(query.get('today') ?? 3), streak: Number(query.get('streak') ?? 5) };
  return {
    ...common, ...(state === 'paused' && { by: session.by }),
    step: {
      index, id: exercise.id, area: exercise.area, title: text('title') ?? say(exercise.title), help: text('help') ?? say(exercise.help), howTo: say(exercise.how_to),
      elapsedMs: position(), totalMs: length(exercise.phases), ticking: state === 'running',
      phases: exercise.phases.map(p => ({ ...p, cue: text('cue') ?? say(p.cue) }))
    }
  };
}

function change(changes) {
  Object.assign(session, changes, { changed: now() });
  clearTimeout(session.end);
  if (session.state === 'running') session.end = setTimeout(() => goTo(session.index + 1, 'done'), length(routine[session.index].phases) - session.passed);
  if (session.state !== 'closed') emit('snapshot', snapshot());
}

function goTo(index, mark) {
  if (mark) routine[session.index].mark = mark;
  if (index < routine.length) routine[index].mark = 'todo';
  change({ state: index < routine.length ? 'running' : 'done', index, stepId: session.stepId + 1, passed: 0, since: now() });
}

function click({ sessionId, stepId, type }) {
  if (sessionId !== 1 || stepId !== session.stepId || type === 'engage' || now() - session.changed < 400) return;
  if (type === 'start') change({ state: 'running', stepId: 2, passed: 0, since: now() });
  if (type === 'pause') change({ passed: position(), state: 'paused', by: 'user' });
  if (type === 'resume') change({ state: 'running', since: now() });
  if (type === 'next') goTo(session.index + 1, position() * 2 >= length(routine[session.index].phases) ? 'done' : 'skipped');
  if (type === 'previous') goTo(Math.max(0, session.index - 1));
  if (type === 'stop' || type === 'snooze') change({ state: 'closed' });
}

/* ---------- settings ---------- */

const view = {
  ...data.settings, version: '2.0.0', firstRun: query.has('first'), startWithWindows: true,
  status: JSON.parse(query.get('status') ?? '{"state":"counting","minutes":23}'), notices: JSON.parse(query.get('notices') ?? '[]')
};
const place = ({ id }) => (settings.exerciseOrder.includes(id) ? settings.exerciseOrder.indexOf(id) : 1e9);
const settingsView = () => ({
  ...view, rev: ++rev, look: look(), settings: structuredClone(settings),
  exercises: view.exercises.map(e => ({ ...e, title: say(data.exercises.find(x => x.id === e.id).title), on: settings.exercises[e.id] ?? e.on })).sort((a, b) => place(a) - place(b))
});

function set(patch) {
  const next = { ...settings.workHours, ...patch.workHours };
  if (next.start === next.end) throw 'workHours needs two different times such as "09:00"';
  if (!next.days.length) throw 'workHours.days needs at least one day from 0 (Sunday) to 6';
  for (const [key, value] of Object.entries(patch)) settings[key] = value?.constructor === Object ? { ...settings[key], ...value } : value;
  emit('settings', settingsView());
}

function run(task) {
  if (task === 'pauseHour') view.status = { state: 'paused', until: new Date(Date.now() + 36e5 - new Date().getTimezoneOffset() * 6e4).toISOString().slice(0, 16) };
  if (task === 'resume') view.status = { state: 'counting', minutes: 30 };
  emit('settings', settingsView());
}

function history() {
  if (!query.has('days')) return { ...data.history, streak: 0, today: { completed: 0, partial: 0, skipped: 0, missed: 0, seconds: 0 }, days: data.history.days.map(d => ({ ...d, completed: 0, seconds: 0 })) };
  const taken = [4, 6, 3, 0, 5, 7, 3], days = data.history.days.map((d, i) => ({ ...d, completed: taken[i], partial: i % 3 === 1 ? 1 : 0, skipped: i % 2, missed: i === 2 ? 2 : 0, seconds: taken[i] * 178 }));
  return { streak: 3, today: days.at(-1), days };
}

/* ---------- bridge ---------- */

const emit = (event, payload) => listeners[event]?.({ payload: structuredClone(payload) });
const answers = {
  card_connect: snapshot, card_intent: ({ intent }) => click(intent),
  settings_get: settingsView, settings_set: ({ patch }) => set(patch), settings_do: ({ task }) => run(task),
  settings_start_with_windows: ({ on }) => { view.startWithWindows = on; emit('settings', settingsView()); },
  history_get: history, page_error: ({ message }) => console.error(message)
};
window.__TAURI__ = {
  core: { invoke: async (command, args) => { calls.push([command, args]); return structuredClone(await answers[command]?.(args)); } },
  webviewWindow: { getCurrentWebviewWindow: () => ({ listen: async (event, handler) => { listeners[event] = handler; } }) }
};
window.mock = { calls, session, routine, settings, click, change, goTo };
if (session.state === 'running') change({ passed: session.passed });
