// The mascot player: draws one character on a canvas, at most 30 times a second, and not at all while nothing moves.
import { CHARACTERS } from './characters.js';
import { drawFigure, drawGrip } from './draw.js';
import { GROUND_SPEED, POSE_NAMES, propsOf, track } from './poses.js';
import { drawProps } from './props.js';
import { solve } from './rig.js';

export { CHARACTERS, STAGE } from './characters.js';
export { POSE_NAMES };

const FRAME = 1000 / 30;

// The part of the 200 x 200 design box that stays visible: [x, y, width, height].
export const VIEWS = { full: [27, 5, 146, 184], bust: [36, 14, 136, 120], ledge: [42, 32, 116, 112] };

/** Paints one pose on a canvas of width x height device pixels. The view is centred and stands on the bottom edge. */
export function paint(ctx, pose, { character = 'toni', theme = 'light', view = 'full', width, height }) {
  const ch = CHARACTERS[character], [x, y, w, h] = VIEWS[view], scale = Math.min(width / w, height / h);
  const skeleton = solve(pose, ch), props = propsOf(pose), pace = GROUND_SPEED * ch.stance;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, width, height);
  ctx.setTransform(scale, 0, 0, scale, (width - w * scale) / 2 - x * scale, height - (y + h) * scale);
  drawProps(ctx, 'back', props, theme, pace);
  drawFigure(ctx, skeleton, theme);
  drawProps(ctx, 'front', props, theme, pace);
  drawGrip(ctx, skeleton);
}

// The pose on screen as a plain pose, so that a new phase can start from the middle of a movement.
function freeze(pose, character) {
  if (!pose.lh?.mix && !pose.rh?.mix) return pose;
  const { arms } = solve(pose, CHARACTERS[character]);
  const hold = a => ({ at: 'shoulder', x: a.tip.x - a.root.x, y: a.tip.y - a.root.y });
  return { ...pose, lh: hold(arms.l), rh: hold(arms.r) };
}

/**
 * Creates a mascot on a canvas. The canvas is sized with CSS; the drawing follows its size and the screen's pixel ratio.
 *
 * options: character 'toni' | 'sammy', theme 'light' | 'dark', reducedMotion, view 'full' | 'bust' | 'ledge'.
 *
 * play(phase)  phase is a pose or clip name, or { pose, move } with move in seconds. The mascot moves there from
 *              wherever it is and stays. Extra fields of a timeline phase (hold, cue, chime) are ignored.
 * setTime(ms)  shows the current phase at exactly that time and stays there until resume() or play().
 * set(options) changes any of the options in place.
 */
export function createMascot(canvas, options = {}) {
  const ctx = canvas.getContext('2d');
  const look = { character: 'toni', theme: 'light', reducedMotion: false, view: 'full', ...options };
  let current = track({}, { pose: 'idle', move: 0 }, look.reducedMotion);
  let phase = { pose: 'idle', move: 0 }, from = {};
  // Milliseconds into the phase: what had passed when the clock was last set, plus the time since then unless paused.
  let passed = 0, since = performance.now();
  let timer = 0, frame = 0, lastDraw = 0, alive = true;

  const elapsed = () => (passed + (since === null ? 0 : performance.now() - since)) / 1000;

  // One canvas pixel per screen pixel, or the lines blur at 125% and 150%. `exact` is the browser's own rounding;
  // under an emulated pixel ratio it is off, and then the plain product is right.
  function fit(exact) {
    const size = (css, box) => { const px = css * devicePixelRatio; return Math.abs(box - px) < 1.5 ? box : Math.round(px); };
    const width = size(canvas.clientWidth, exact?.inlineSize), height = size(canvas.clientHeight, exact?.blockSize);
    if (canvas.width === width && canvas.height === height) return false;
    canvas.width = width;
    canvas.height = height;
    return true;
  }

  function halt() {
    clearTimeout(timer);
    cancelAnimationFrame(frame);
    timer = frame = 0;
  }

  // Draw now, then sleep until the picture changes: one frame while moving, seconds while holding, forever when still.
  function run() {
    halt();
    if (!alive) return;
    lastDraw = performance.now();
    const { pose, rest } = current.sample(elapsed());
    if (canvas.width && canvas.height) paint(ctx, pose, { ...look, width: canvas.width, height: canvas.height });
    // A hidden page keeps one up-to-date picture, so that it is complete the moment it is shown.
    if (since === null || rest === Infinity || document.hidden) return;
    timer = setTimeout(() => { frame = requestAnimationFrame(next); }, Math.max(rest * 1000, FRAME - 9));
  }

  function next() {
    if (performance.now() - lastDraw < FRAME - 3) frame = requestAnimationFrame(next);
    else run();
  }

  // Reports a new size and also a move to a monitor with another scale.
  const observer = new ResizeObserver(([entry]) => { if (fit(entry.devicePixelContentBoxSize[0])) run(); });
  observer.observe(canvas, { box: 'device-pixel-content-box' });
  document.addEventListener('visibilitychange', run);
  fit();
  run();

  return {
    play(next) {
      const wanted = typeof next === 'string' ? { pose: next } : next;
      const start = freeze(current.sample(elapsed()).pose, look.character);
      // Even a phase without a move eases in, so that nothing ever jumps.
      const upcoming = track(start, { ...wanted, move: Math.max(0.3, wanted.move ?? 0.6) }, look.reducedMotion);
      // A loop that is already running carries on: repeated phases must not make it stutter.
      if (upcoming.loops && upcoming.name === current.name) passed = elapsed() * 1000;
      else { current = upcoming; phase = wanted; from = start; passed = 0; }
      since = performance.now();
      run();
    },
    setTime(ms) {
      passed = ms;
      since = null;
      run();
    },
    pause() {
      passed = elapsed() * 1000;
      since = null;
      run();
    },
    resume() {
      since ??= performance.now();
      run();
    },
    set(changes) {
      const motion = look.reducedMotion;
      Object.assign(look, changes);
      if (look.reducedMotion !== motion) current = track(from, phase, look.reducedMotion);
      run();
    },
    destroy() {
      alive = false;
      halt();
      observer.disconnect();
      document.removeEventListener('visibilitychange', run);
      canvas.width = canvas.height = 0;
    }
  };
}
