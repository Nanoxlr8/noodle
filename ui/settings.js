// The Settings window. Each section is built once per language and then only updated, so focus and typing survive.
import { chime } from './chime.js';
import { choice, corners, row, segments, sortable, stepper, times, toggle, weekdays } from './controls.js';
import { connectSettings } from './host.js';
import { createMascot, paint } from './mascot/mascot.js';
import { track } from './mascot/poses.js';
import { appear, applyLook, el, icon, reducedMotion } from './parts.js';
import { LOCALE, WORDS } from './words.js';

const $ = id => document.getElementById(id);
const MOVES = {
  wave: 'body', idle: 'body', walk: 'walk', celebrate: 'body', sleepy: 'body', peek: 'body', rollBack: 'shoulders', neckRight: 'neck', trapRight: 'neck',
  tuckIn: 'neck', doorLean: 'chest', seatArch: 'back', twistRight: 'back', lookFar: 'eyes', wristRight: 'wrists'
};

let host, view, words;
let current = 'schedule', built = ''; // The section on screen, and what it was built for
let live = [];                        // update(view) of everything in it
let mascot;                           // The one moving mascot, if the section has one

/* ---------- pieces ---------- */

/** A still picture, painted once and again only if the look changes. */
function picture(pose, area, viewName = 'full', of) {
  const canvas = el('canvas', { 'aria-hidden': 'true' });
  let done = '';
  if (area) canvas.style.background = `var(--stage-${area})`;
  live.push(({ look: { mascot: chosen, theme } }) => {
    const character = of ?? chosen, key = `${character} ${theme} ${devicePixelRatio}`;
    if (key === done) return;
    done = key;
    // The size is known once the element is on the page.
    requestAnimationFrame(() => {
      const width = Math.round(canvas.clientWidth * devicePixelRatio), height = Math.round(canvas.clientHeight * devicePixelRatio);
      if (!width) { done = ''; return; }
      Object.assign(canvas, { width, height });
      paint(canvas.getContext('2d'), track({}, { pose }, true).sample(0).pose, { character, theme, view: viewName, width, height });
    });
  });
  return canvas;
}

function actor(viewName) {
  const canvas = el('canvas', { 'aria-hidden': 'true' });
  mascot = createMascot(canvas, { view: viewName, reducedMotion: reducedMotion.matches, character: view.look.mascot, theme: view.look.theme });
  live.push(({ look }) => mascot.set({ character: look.mascot, theme: look.theme }));
  return canvas;
}

const heading = text => el('h2', { text });
const title = () => el('h1', { text: words.sections[current] });

/** A row for a setting: `read` takes the value from the view, `save` sends the new one. */
function setting(key, make, { read = v => v.settings[key], save = value => host.set({ [key]: value }), problem = words.problems.other, wrap } = {}) {
  const part = row(key, words.fields[key], make, save, problem, wrap);
  live.push(v => part.update(read(v)));
  return part.element;
}

const group = (...rows) => el('div', { class: 'group' }, ...rows);
const minutes = (min, max, step) => stepper({ min, max, step, unit: words.unit, less: words.less, more: words.more });
const named = (key, values) => segments(key, values.map(value => [value, words[key][value]]));

/* ---------- sections ---------- */

const POSES = { counting: 'wave', break: 'celebrate', snoozed: 'idle', waiting: 'idle', paused: 'sleepy', off: 'sleepy', outsideHours: 'sleepy', empty: 'idle' };

function schedule() {
  const canvas = actor('bust'), line = el('h1'), about = el('p'), actions = el('div', { class: 'actions' });
  let drawn = '';
  live.push(({ status, firstRun, look }) => {
    const [first, second] = firstRun ? words.welcome(words.cast[look.mascot][0]) : words.status[status.state](status);
    line.textContent = first;
    about.textContent = second;
    if (drawn === status.state) return;
    drawn = status.state;
    const tasks = status.state === 'paused' ? ['resume', 'takeBreak'] : status.state === 'break' ? [] : status.state === 'empty' ? [] : status.state === 'off' ? ['takeBreak'] : ['takeBreak', 'pauseHour', 'pauseUntilTomorrow'];
    actions.replaceChildren(...tasks.map((task, i) => el('button', { class: `button${i ? '' : ' primary'}`, text: words.tasks[task], onclick: () => host.run(task) })));
    mascot.play(firstRun ? 'wave' : POSES[status.state]);
  });
  const hours = change => host.set({ workHours: change });
  const first = view.look.lang === 'ar' ? 6 : 0, order = Array.from({ length: 7 }, (_, i) => (first + i) % 7);
  // 1 March 2026 is a Sunday.
  const names = style => Array.from({ length: 7 }, (_, i) => new Intl.DateTimeFormat(LOCALE[view.look.lang], { weekday: style }).format(new Date(2026, 2, 1 + i)));
  const times_ = setting('hours', times(words), { read: v => v.settings.workHours, save: hours, problem: words.problems.hours });
  const days = setting('days', weekdays(order, { short: names(view.look.lang === 'ar' ? 'narrow' : 'short'), long: names('long') }), { read: v => v.settings.workHours.days, save: list => hours({ days: list }), problem: words.problems.days, wrap: true });
  live.push(({ settings }) => { times_.hidden = days.hidden = !settings.workHours.enabled; });
  return [
    el('div', { id: 'hero' }, canvas, el('div', {}, line, about, actions)),
    heading(words.groups.reminders),
    group(
      setting('reminders', toggle()),
      setting('intervalMin', minutes(5, 240, 5)),
      setting('idleResetMin', minutes(1, 60, 5)),
      setting('snoozeMin', segments('snooze', [5, 10, 30].map(n => [n, words.minutes(n)])))
    ),
    heading(words.groups.hours),
    group(
      setting('smartPause', toggle()),
      setting('workHours', toggle(), { read: v => v.settings.workHours.enabled, save: enabled => hours({ enabled }) }),
      times_, days,
      setting('startWithWindows', toggle(), { read: v => v.startWithWindows, save: on => host.startWithWindows(on) })
    )
  ];
}

function exercises() {
  const list = el('div', { class: 'group', role: 'list' }), said = el('p', { class: 'unseen', role: 'status' });
  const rows = new Map();
  const ids = () => [...list.querySelectorAll('[data-sort]')].map(item => item.dataset.sort);

  function exercise({ id, area, pose }) {
    const walks = area === 'walk', nameId = `exercise-${id}`, name = el('b', { id: nameId }), about = el('small');
    const grip = el('button', { class: `grip${walks ? ' none' : ''}`, tabindex: walks ? -1 : 0 }, icon('grip'));
    const { element: on, update } = toggle()(value => host.set({ exercises: { [id]: value } }));
    on.setAttribute('aria-labelledby', nameId);
    const element = el('div', { class: 'row exercise', role: 'listitem', ...(!walks && { 'data-sort': id }) }, grip, picture(pose, area), el('div', { class: 'name' }, name, about), on);
    return {
      element,
      update(e) {
        name.textContent = e.title;
        grip.setAttribute('aria-label', words.move(e.title));
        about.textContent = [words.seconds(e.seconds), words.areas[area], ...(walks ? [words.walkHint] : [])].join(' · ');
        update(e.on);
      }
    };
  }

  live.push(({ exercises: all }) => {
    if (list.querySelector('.held')) return;
    const sorted = [...all].sort((a, b) => (a.area === 'walk') - (b.area === 'walk')), kept = new Set(all.map(e => e.id));
    for (const [id, part] of rows) if (!kept.has(id)) { part.element.remove(); rows.delete(id); }
    sorted.forEach((e, i) => {
      if (!rows.has(e.id)) rows.set(e.id, exercise(e));
      const { element, update } = rows.get(e.id);
      update(e);
      if (list.children[i] !== element) list.insertBefore(element, list.children[i] ?? null);
    });
  });
  sortable(list, element => {
    const order = ids(), id = element.dataset.sort;
    if (order.join() === view.exercises.filter(e => e.area !== 'walk').map(e => e.id).join()) return;
    said.textContent = words.moved(rows.get(id).element.querySelector('b').textContent, order.indexOf(id) + 1, order.length);
    host.set({ exerciseOrder: order });
  });
  return [
    title(),
    group(
      setting('routineMin', segments('routine', [1, 3, 5].map(n => [n, words.minutes(n)]))),
      setting('walkEvery', choice([0, 1, 2, 3, 4, 5, 6, 8, 10], words.walkOptions))
    ),
    heading(words.groups.exercises),
    list, said,
    el('small', { class: 'hint', text: words.exercisesHint })
  ];
}

function look() {
  const listen = el('button', { class: 'button', onclick: () => chime('end') }, icon('sound'), words.listen);
  const sound = setting('sound', toggle());
  sound.querySelector('.switch').before(listen);
  return [
    title(),
    heading(words.groups.appearance),
    group(setting('language', named('language', ['system', 'en', 'ar']), { wrap: true }), setting('theme', named('theme', ['system', 'light', 'dark']), { wrap: true })),
    heading(words.groups.card),
    group(setting('corner', corners(words.corner)), sound)
  ];
}

function cast() {
  const inputs = ['toni', 'sammy'].map(value => el('input', { type: 'radio', name: 'mascot', value, 'aria-label': words.cast[value][0], onchange: () => host.set({ mascot: value }) }));
  live.push(({ settings }) => inputs.forEach(input => { input.checked = input.value === settings.mascot; }));
  const pick = el('div', { class: 'pick', role: 'radiogroup', 'aria-label': words.cast.pick }, ...inputs.map(input =>
    el('label', {}, input, el('div', { class: 'choice' }, picture('wave', null, 'full', input.value), el('div', {}, el('b', { text: words.cast[input.value][0] }), el('small', { text: words.cast[input.value][1] }))))));
  const canvas = actor('full');
  const show = pose => {
    canvas.style.setProperty('--stage', `var(--stage-${MOVES[pose]})`);
    mascot.play({ pose, move: 1.2 });
    buttons.forEach((button, i) => button.setAttribute('aria-pressed', Object.keys(MOVES)[i] === pose));
  };
  const buttons = Object.keys(MOVES).map(pose => el('button', { onclick: () => show(pose) }, picture(pose), words.cast.poses[pose]));
  show('wave');
  return [
    title(),
    pick,
    heading(`${words.cast.moves}. ${words.cast.movesHint}`),
    el('div', { id: 'moves' }, canvas, el('div', { id: 'poses' }, ...buttons))
  ];
}

function history() {
  const page = el('div');
  live.push(async () => {
    const { days, streak, today } = await host.history(7), { history: text } = words;
    if (!page.isConnected) return; // The user is already somewhere else.
    const taken = days.map(d => d.completed + d.partial), left = days.map(d => d.skipped + d.missed), most = Math.max(4, ...days.map((_, i) => taken[i] + left[i]));
    if (!Math.max(...taken, ...left) && !streak) {
      if (!page.querySelector('.empty')) page.replaceChildren(group(el('div', { class: 'empty' }, actor('full'), el('b', { text: text.empty }), el('small', { text: text.emptyHelp }))));
      mascot.play('sleepy');
      return;
    }
    const tile = (value, name, sign) => el('div', { class: 'tile' }, el('strong', {}, ...(sign ? [icon(sign)] : []), String(value)), el('small', { text: name }));
    const format = options => new Intl.DateTimeFormat(LOCALE[view.look.lang], options);
    const bar = (n, name) => {
      const part = el('i', { class: name });
      part.style.height = `${(n / most) * 122}px`;
      return part;
    };
    page.replaceChildren(
      el('div', { class: 'tiles' }, tile(streak, text.streak, 'flame'), tile(today.completed + today.partial, text.today), tile(Math.round(days.reduce((sum, d) => sum + d.seconds, 0) / 60), text.week)),
      heading(text.chart),
      el('div', { class: 'group chart' },
        el('ol', {}, ...days.map((d, i) => {
          const date = new Date(`${d.date}T12:00`), about = text.day(format({ weekday: 'long', day: 'numeric', month: 'long' }).format(date), { taken: taken[i], left: left[i] });
          return el('li', { title: about, 'aria-label': about },
            el('div', { class: 'bars', 'aria-hidden': 'true' }, el('em', { text: taken[i] || '' }), ...(left[i] ? [bar(left[i], 'left')] : []), ...(taken[i] ? [bar(taken[i], '')] : [])),
            el('span', { 'aria-hidden': 'true', text: format({ weekday: 'short' }).format(date) }));
        })),
        el('div', { class: 'legend' }, el('span', { text: text.taken }), el('span', { class: 'left', text: text.left })))
    );
  });
  return [title(), page];
}

function about() {
  const { line, privacy, folder, restore, api } = words.about;
  const info = ([name, hint, label], onclick) => el('div', { class: 'row' }, el('div', { class: 'name' }, el('b', { text: name }), el('small', { text: hint })), ...(onclick ? [el('button', { class: 'button', text: label, onclick })] : []));
  // The first click asks, the second one does it.
  const restoring = info(restore, ({ target }) => {
    if (target.textContent === restore[2]) { target.textContent = restore[3]; return; }
    target.textContent = restore[2];
    host.run('restoreExercises');
  });
  return [
    el('div', { id: 'about' }, picture('idle', 'body', 'bust'), el('div', {}, el('h1', { text: view.look.lang === 'ar' ? 'نودل' : 'Noodle' }), el('small', { text: line(view.version) }))),
    group(info(privacy), info(folder, () => host.run('openFolder')), restoring, info([api[0], api[1](view.settings.api.port)]))
  ];
}

const SECTIONS = { schedule, exercises, look, cast, history, about };

/* ---------- frame ---------- */

function navigation() {
  const brand = el('div', { id: 'brand' }, el('canvas', { 'aria-hidden': 'true' }), el('span', { text: view.look.lang === 'ar' ? 'نودل' : 'Noodle' }));
  $('sections').setAttribute('aria-label', words.navigation);
  $('sections').replaceChildren(brand, ...Object.keys(SECTIONS).map(name =>
    el('button', { title: words.sections[name], 'aria-label': words.sections[name], 'aria-current': name === current && 'page', onclick: () => open(name) }, icon(name), el('span', { text: words.sections[name] }))));
}

function open(name) {
  current = name;
  built = '';
  update();
  $('content').scrollTop = 0;
  appear($('section'));
}

function update() {
  const key = `${current} ${view.look.lang}`;
  words = WORDS[view.look.lang];
  if (key !== built) {
    built = key;
    const focused = document.activeElement?.id;
    mascot?.destroy();
    mascot = null;
    live = [];
    navigation();
    const canvas = document.querySelector('#brand canvas'), small = picture('idle', null, 'bust');
    canvas.replaceWith(small);
    $('section').replaceChildren(...SECTIONS[current]());
    if (focused) $(focused)?.focus();
  }
  // Updating may add more to the list; those run in the same pass.
  for (const refresh of live) refresh(view);
}

function draw(next) {
  view = next;
  applyLook(view.look);
  update();
  $('notices').replaceChildren(...view.notices.map(notice => el('div', { class: 'notice' }, icon('notice'), el('p', { text: words.notices[notice.type](notice) }))));
}

window.addEventListener('blur', () => mascot?.pause());
window.addEventListener('focus', () => mascot?.resume());
reducedMotion.addEventListener('change', () => mascot?.set({ reducedMotion: reducedMotion.matches }));
host = await connectSettings(draw);
