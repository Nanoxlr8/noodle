// The break card. It draws the host's snapshots; one timeline (`step.phases`) drives mascot, cue, ring, count and sound.
import { chime } from './chime.js';
import { connectCard, elapsed, phaseAt } from './host.js';
import { createMascot } from './mascot/mascot.js';
import { appear, applyLook, el, icon, reducedMotion } from './parts.js';
import { WORDS } from './words.js';

const ENGAGE_EVERY = 5000;
const $ = id => document.getElementById(id);
const root = document.documentElement;
const mascot = createMascot($('mascot'), { view: 'bust', reducedMotion: reducedMotion.matches });
reducedMotion.addEventListener('change', () => mascot.set({ reducedMotion: reducedMotion.matches }));

let snapshot, words, act, timer;
let shown = ''; // The phase on screen, as "stepId:index"
let engagedAt = -Infinity;

const click = (type, extra) => () => act(type, extra);

function write(id, text) {
  if ($(id).textContent === text) return false;
  $(id).textContent = text;
  return true;
}

function round(name, label, onclick, extra) {
  return el('button', { class: 'round', 'aria-label': label, title: label, onclick, ...extra }, icon(name));
}

/* ---------- reminder ---------- */

function showSnoozeOptions(open) {
  $('ask-actions').hidden = open;
  $('snooze-options').hidden = !open;
  appear($(open ? 'snooze-options' : 'ask-actions'), 3);
}

function drawNudge() {
  const { kind, screenMin, routineSec, snoozeMin, snoozeOptions } = snapshot;
  write('ask', words[kind]);
  write('ask-about', words.about(screenMin, Math.max(1, Math.round(routineSec / 60))));
  $('ask-actions').replaceChildren(
    el('button', { class: 'button primary', text: words.start, onclick: click('start') }),
    el('div', { class: 'split' },
      el('button', { class: 'button', text: words.snooze(snoozeMin), onclick: click('snooze', { minutes: snoozeMin }) }),
      el('button', { class: 'button', 'aria-label': words.snoozeMore, title: words.snoozeMore, onclick: () => showSnoozeOptions(true) }, icon('more')))
  );
  $('snooze-options').setAttribute('aria-label', words.snoozeFor);
  $('snooze-options').replaceChildren(...snoozeOptions.map(minutes =>
    el('button', { class: 'button', text: words.snoozeOption(minutes), onclick: click('snooze', { minutes }) })));
  mascot.set({ view: 'bust' });
  mascot.play('wave');
}

/* ---------- exercise ---------- */

function showHowTo(open) {
  $('how-to').hidden = !open;
  $('now').hidden = $('stop').hidden = open;
  $('how-to').scrollTop = 0;
  $('how').setAttribute('aria-expanded', open);
  fitCue();
  appear($(open ? 'how-to' : 'now'), 3);
}

// The biggest cue that leaves room for the rest, on two lines at most.
function fitCue() {
  const cue = $('cue'), now = $('now');
  if (now.hidden) return;
  for (const size of ['', 'size-1', 'size-2', 'size-3']) {
    cue.className = size;
    const lines = Math.round(cue.offsetHeight / parseFloat(getComputedStyle(cue).lineHeight));
    if (lines <= 2 && now.scrollHeight <= now.clientHeight) return;
  }
}

const clock = seconds => (seconds < 60 ? String(seconds) : `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`);

// Everything that follows the clock. Then sleeps until the next number or phase is due.
function tick() {
  clearTimeout(timer);
  const { step, state } = snapshot, ms = elapsed(snapshot), { phase, index, passed, left, moving } = phaseAt(step, ms);
  const key = `${snapshot.stepId}:${index}`;
  if (key !== shown) {
    const [stepId, before] = shown.split(':').map(Number);
    if (stepId === snapshot.stepId && before === index - 1) ring(step.phases[before].chime);
    shown = key;
    mascot.play({ pose: phase.pose, move: phase.moveMs / 1000 });
    if (passed > 400) mascot.setTime(passed);
    mascot[step.ticking ? 'resume' : 'pause']();
  }
  const cue = state === 'running' ? phase.cue : words[snapshot.by === 'away' ? 'away' : 'paused'];
  if (write('cue', cue)) {
    fitCue();
    appear($('cue'));
  }
  // The countdown starts when the pose is reached.
  const seconds = Math.ceil(Math.min(left, phase.holdMs) / 1000);
  const text = phase.reps ? `${phase.rep}/${phase.reps}` : clock(seconds);
  write('left', text);
  $('left').className = text.length > 2 ? 'wide' : '';
  const full = phase.reps ? phase.rep / phase.reps : Math.min(1, (seconds * 1000) / Math.max(1000, phase.holdMs));
  $('arc').style.strokeDashoffset = 1 - full;
  $('arc').style.opacity = full ? 1 : 0;
  $('routine').children[step.index].firstChild.style.transform = `scaleX(${ms / step.totalMs})`;
  if (!step.ticking || ms >= step.totalMs) return;
  const wait = moving ? phase.moveMs - passed : phase.reps ? left : left % 1000 || 1000;
  timer = setTimeout(tick, wait + 5);
}

function drawExercise(isNew) {
  const { step, steps, state, by } = snapshot, paused = state === 'paused';
  write('place', `${words.place(step.index + 1, steps.length)} · ${step.title}`);
  write('help', !paused ? step.help : by === 'away' ? words.awayHelp : words.pausedHelp);
  $('help').title = step.help;
  if (isNew) {
    $('how-to').replaceChildren(...step.howTo.map(text => el('li', { text })));
    $('buttons').replaceChildren(
      round('help', words.howTo, () => showHowTo($('how-to').hidden), { id: 'how', 'aria-controls': 'how-to', hidden: !step.howTo.length }),
      round('previous', words.previous, click('previous')),
      round('pause', words.pause, click('pause'), { id: 'pause' }),
      round('play', words.resume, click('resume'), { id: 'resume' }),
      round('next', words.next, click('next'))
    );
    showHowTo(false);
  }
  $('pause').hidden = paused;
  $('resume').hidden = !paused;
  mascot.set({ view: 'full' });
  mascot[step.ticking ? 'resume' : 'pause']();
  tick();
  fitCue();
}

/* ---------- done ---------- */

function drawDone() {
  const { exercises, seconds, today, streak } = snapshot;
  write('praise', exercises ? words.done : words.nothingDone);
  write('summary', words.doneHelp(exercises, seconds));
  $('badges').replaceChildren(
    ...(today ? [el('span', {}, icon('check'), words.today(today))] : []),
    ...(streak ? [el('span', {}, icon('flame'), words.streak(streak))] : [])
  );
  mascot.set({ view: 'full' });
  mascot.play(exercises ? 'celebrate' : 'wave');
}

/* ---------- every snapshot ---------- */

const ring = name => { if (name && snapshot.sound) chime(name); };

function drawRoutine() {
  const { steps, step } = snapshot;
  if ($('routine').children.length !== steps.length) $('routine').replaceChildren(...steps.map(() => el('i', {}, el('b'))));
  steps.forEach(({ mark }, i) => {
    const part = $('routine').children[i];
    part.className = mark;
    if (i !== step?.index) part.firstChild.style.transform = `scaleX(${mark === 'todo' ? 0 : 1})`;
  });
}

function draw(next) {
  const last = snapshot;
  snapshot = next;
  clearTimeout(timer);
  const { look, state, step, steps, stepId, kind } = snapshot;
  const isNew = last?.stepId !== stepId || last.look.lang !== look.lang || Boolean(last.step) !== Boolean(step);
  words = WORDS[look.lang].card;
  applyLook(look);
  mascot.set({ character: look.mascot, theme: look.theme });
  root.dataset.state = state;
  $('stage').style.setProperty('--stage', `var(--stage-${step?.area ?? (state === 'nudge' ? (kind === 'walk' ? 'walk' : steps[0]?.area ?? 'body') : 'body')})`);
  $('nudge').hidden = state !== 'nudge';
  $('exercise').hidden = !step;
  $('finish').hidden = state !== 'done';
  $('stop').hidden = Boolean(step) && !isNew && !$('how-to').hidden;
  $('stop').setAttribute('aria-label', words.close);
  $('stop').title = words.close;
  drawRoutine();

  // The last sound of an exercise belongs to its end, which is when the next one arrives.
  if (state === 'done' && last?.step && snapshot.exercises) ring('done');
  else if (last?.step && last.stepId !== stepId && steps[last.step.index]?.mark === 'done') ring(last.step.phases.at(-1).chime);

  if (step) drawExercise(isNew);
  else if (isNew || last.state !== state) (state === 'nudge' ? drawNudge : drawDone)();
  if (last && last.state !== state && !(last.step && step)) appear(document.querySelector('section:not([hidden])'));
}

// The window may grow only after the first exercise is drawn.
window.addEventListener('resize', () => { if (snapshot?.step) fitCue(); });
$('stop').append(icon('close'));
$('stop').addEventListener('click', () => act('stop'));
document.addEventListener('pointermove', () => {
  if (snapshot?.state !== 'nudge' || performance.now() - engagedAt < ENGAGE_EVERY) return;
  engagedAt = performance.now();
  act?.('engage');
});
act = await connectCard(draw);
