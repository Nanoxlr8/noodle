import { connectCard, elapsed, phaseAt } from './host.js';

const WORDS = {
  en: { nudge: 'Time to unwind?', screen: m => `${m} min at the screen`, start: 'Start', snooze: m => `Snooze ${m} min`, pause: 'Pause', resume: 'Resume', previous: 'Back', next: 'Skip', stop: 'Close', done: 'Nice work', streak: n => `Streak: ${n}` },
  ar: { nudge: 'حان وقت الراحة؟', screen: m => `${m} دقيقة أمام الشاشة`, start: 'ابدأ', snooze: m => `بعد ${m} دقائق`, pause: 'إيقاف مؤقت', resume: 'متابعة', previous: 'السابق', next: 'تخطٍّ', stop: 'إغلاق', done: 'أحسنت', streak: n => `أيام متتالية: ${n}` }
};
const $ = id => document.getElementById(id);
const write = (id, text) => { if ($(id).textContent !== text) $(id).textContent = text; };
let snapshot, act, timer;

function button(label, type, extra) {
  const el = document.createElement('button');
  el.textContent = label;
  el.onclick = () => act(type, extra);
  return el;
}

function tick() {
  const { step } = snapshot, { phase, left } = phaseAt(step, elapsed(snapshot));
  write('cue', phase.cue);
  write('left', phase.reps ? `${phase.rep}/${phase.reps}` : String(Math.ceil(left / 1000)));
}

function draw(next) {
  snapshot = next;
  const { look, state, step } = snapshot, words = WORDS[look.lang];
  Object.assign(document.documentElement, { lang: look.lang, dir: look.dir });
  document.documentElement.dataset.theme = look.theme;
  $('stop').setAttribute('aria-label', words.stop);
  clearInterval(timer);
  write('left', '');
  write('count', step ? `${step.index + 1}/${snapshot.steps.length} · ${step.title}` : '');
  write('help', step?.help ?? '');
  if (state === 'nudge') {
    write('cue', words.nudge);
    write('help', words.screen(snapshot.screenMin));
    $('actions').replaceChildren(button(words.start, 'start'), button(words.snooze(snapshot.snoozeMin), 'snooze', { minutes: snapshot.snoozeMin }));
  } else if (state === 'done') {
    write('cue', words.done);
    write('help', words.streak(snapshot.streak));
    $('actions').replaceChildren();
  } else {
    $('actions').replaceChildren(
      button(words.previous, 'previous'),
      state === 'paused' ? button(words.resume, 'resume') : button(words.pause, 'pause'),
      button(words.next, 'next')
    );
    tick();
    if (step.ticking) timer = setInterval(tick, 250);
  }
}

act = await connectCard(draw);
$('stop').onclick = () => act('stop');
document.addEventListener('pointermove', () => { if (snapshot.state === 'nudge') act('engage'); });
