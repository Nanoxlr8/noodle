// Scenery the mascot touches or looks at, in the same coordinates as the rig.
import { GROUND, SEAT } from './rig.js';

const TAU = Math.PI * 2;
const PALETTE = {
  light: { wood: '#D9A877', woodDark: '#B98455', woodLight: '#EBC79C', room: 'rgba(255,253,246,.72)', pad: '#7E9BB0', padDark: '#5F7D93', metal: '#5B4A40', sky: '#CDE8F0', skyLow: '#FDF0D2', hill: '#8DB58B', hillFar: '#B5CFC4', sun: '#F8C04E', frame: '#FFFDF7', mark: 'rgba(110,74,40,.26)', soft: '#C9762F', ledge: '#FFFDFA', ledgeEdge: '#E9DCCB', tree: 'rgba(122,142,84,.34)', confetti: ['#E2502F', '#5DA557', '#F6B73C', '#FFFDF7', '#7FB7D0'] },
  dark: { wood: '#A97C53', woodDark: '#7F5936', woodLight: '#C59A6E', room: 'rgba(255,240,214,.13)', pad: '#6F8CA2', padDark: '#526D82', metal: '#1D1511', sky: '#5F8E9F', skyLow: '#C9A98A', hill: '#4F7A5A', hillFar: '#6E968C', sun: '#F8C04E', frame: '#D8C7B4', mark: 'rgba(255,230,200,.22)', soft: '#F0A263', ledge: '#211C1A', ledgeEdge: '#3B312C', tree: 'rgba(150,176,112,.26)', confetti: ['#FF7A5E', '#7CC274', '#F6B73C', '#FFF3DF', '#8FC4DB'] }
};
export const INK = '#2E1D15';

const box = (c, x, y, w, h, r, fill) => { c.beginPath(); c.roundRect(x, y, w, h, r); c.fillStyle = fill; c.fill(); };
const outlined = (c, x, y, w, h, r, fill, o = 2.4) => { c.beginPath(); c.roundRect(x, y, w, h, r); c.strokeStyle = INK; c.lineWidth = o * 2; c.stroke(); c.fillStyle = fill; c.fill(); };

const BACK = {
  door(c, C) {
    box(c, 48, 22, 104, GROUND - 22, 2, C.room);
    for (const [x, inner] of [[38, 47.5], [152, 152]]) {
      outlined(c, x, 20, 12, GROUND - 19, 1.5, C.wood);
      box(c, inner, 26, 2.5, GROUND - 26, 0, C.woodDark);
    }
    outlined(c, 34, 13, 132, 12, 2.5, C.wood);
    box(c, 36, 14.5, 128, 3, 1.5, C.woodLight);
  },
  chair(c, C, { x, turn }) {
    // turn is 1 for a sitter facing right, -1 for left. In between, the backrest swings round behind the sitter.
    const side = -turn * 38, back = 11 + 25 * (1 - Math.abs(turn)), away = Math.sign(turn) || 1;
    c.translate(x, 0);
    c.lineCap = 'round';
    const rod = (width, color, line) => {
      c.beginPath(); line();
      c.strokeStyle = INK; c.lineWidth = width + 4.8; c.stroke();
      c.strokeStyle = color; c.lineWidth = width; c.stroke();
    };
    rod(4, C.metal, () => { c.moveTo(side, 122); c.lineTo(side, 148); c.quadraticCurveTo(side, 159, side + 15 * away, 159); });
    rod(5, C.metal, () => { c.moveTo(0, 162); c.lineTo(0, 172); });
    rod(4, C.metal, () => { c.moveTo(-22, 174); c.quadraticCurveTo(0, 166, 22, 174); });
    for (const cx of [-23, 23]) { c.beginPath(); c.arc(cx, 177, 3.6, 0, TAU); c.fillStyle = INK; c.fill(); }
    outlined(c, side - back / 2, 106, back, 40, 5.5, C.pad);
    box(c, side + away * (back / 2 - 3) - 1.6, 109, 3.2, 34, 1.6, C.padDark);
    outlined(c, -34, SEAT + 0.5, 64, 10, 5, C.pad);
    box(c, -31, SEAT + 6.2, 58, 3, 1.5, C.padDark);
  },
  window(c, C) {
    const x = 115, y = 30, w = 50, h = 72;
    outlined(c, x, y, w, h, 6, C.frame);
    c.save();
    c.beginPath(); c.roundRect(x + 5, y + 5, w - 10, h - 10, 3); c.clip();
    const sky = c.createLinearGradient(0, y, 0, y + h * 0.8);
    sky.addColorStop(0, C.sky); sky.addColorStop(1, C.skyLow);
    c.fillStyle = sky; c.fillRect(x, y, w, h);
    c.fillStyle = C.sun; c.beginPath(); c.arc(x + 35, y + 25, 6.5, 0, TAU); c.fill();
    c.fillStyle = C.hillFar; c.beginPath(); c.moveTo(x, y + 56); c.lineTo(x + 17, y + 36); c.lineTo(x + 28, y + 48); c.lineTo(x + 38, y + 40); c.lineTo(x + w, y + 58); c.lineTo(x + w, y + h); c.lineTo(x, y + h); c.fill();
    c.fillStyle = C.hill; c.beginPath(); c.moveTo(x, y + 60); c.quadraticCurveTo(x + 22, y + 48, x + w, y + 62); c.lineTo(x + w, y + h); c.lineTo(x, y + h); c.fill();
    c.restore();
    box(c, x + w / 2 - 1.5, y + 4, 3, h - 8, 0, C.frame);
    outlined(c, x - 4, y + h - 1, w + 8, 6, 2, C.frame, 2.2);
  }
};

function arcs(way) {
  // A round arrow beside each shoulder shows which way it rolls.
  return (c, C, { clock }) => {
    c.lineCap = 'round';
    c.strokeStyle = c.fillStyle = C.soft;
    c.lineWidth = 3.2;
    for (const side of [-1, 1]) {
      c.save();
      c.translate(100 + side * 49, 78);
      c.scale(side * way, 1);
      c.rotate((clock / 2.4) * TAU - 2.2);
      c.beginPath(); c.arc(0, 0, 9, 0.5, 5.1); c.stroke();
      c.rotate(5.1);
      c.beginPath(); c.moveTo(4, 0); c.lineTo(14, 0); c.lineTo(9, 7.4); c.closePath();
      c.lineWidth = 1.6; c.fill(); c.stroke();
      c.restore();
    }
  };
}
BACK.arcsBack = arcs(1);
BACK.arcsForward = arcs(-1);

// Points back at the mascot: the way the head slides in a chin tuck, or the fingers are pulled in a wrist stretch.
BACK.arrow = (c, C, { turn }) => {
  c.translate(100 + Math.sign(turn) * 47, 58);
  c.scale(-Math.sign(turn), 1);
  c.lineCap = 'round';
  c.strokeStyle = c.fillStyle = C.soft;
  c.lineWidth = 3.2;
  c.beginPath(); c.moveTo(-11, 0); c.lineTo(4, 0); c.stroke();
  c.beginPath(); c.moveTo(4, -5); c.lineTo(11.4, 0); c.lineTo(4, 5); c.closePath();
  c.lineWidth = 1.6; c.fill(); c.stroke();
};

BACK.path = (c, C, { clock, pace }) => {
  const loop = (at, span) => ((at % span) + span) % span;
  // Far cypresses drift slowly, ground marks pass at exactly the speed of the planted foot.
  for (let i = 0; i < 4; i++) {
    const x = loop(i * 62 - clock * pace * 0.22, 248) - 24, tall = [84, 62, 98, 72][i];
    c.beginPath(); c.moveTo(x, GROUND - 5); c.bezierCurveTo(x - 15, GROUND - 12, x - 11, GROUND - tall * 0.7, x, GROUND - tall); c.bezierCurveTo(x + 11, GROUND - tall * 0.7, x + 15, GROUND - 12, x, GROUND - 5);
    c.fillStyle = C.tree; c.fill();
  }
  c.strokeStyle = C.mark; c.lineCap = 'round'; c.lineWidth = 2.6;
  c.beginPath(); c.moveTo(-10, GROUND - 5); c.lineTo(210, GROUND - 5); c.lineWidth = 1.6; c.stroke();
  c.lineWidth = 2.8;
  for (let i = 0; i < 5; i++) { const x = loop(i * 50 - clock * pace, 250) - 25; c.beginPath(); c.moveTo(x, GROUND + 6); c.lineTo(x + 13, GROUND + 6); c.stroke(); }
};

// Seconds until the last piece has landed.
export const CONFETTI_TIME = 3;
const PIECES = Array.from({ length: 26 }, (_, i) => {
  const n = k => { const v = Math.sin((i + 1) * k) * 43758.5453; return v - Math.floor(v); };
  return { x: 18 + 164 * n(12.98), start: 0.7 * n(78.23), fall: 1.5 + 0.8 * n(37.71), swing: 5 + 7 * n(9.31), spin: 2 + 5 * n(51.17), tone: i % 5, long: 4.5 + 2.5 * n(23.4) };
});

const FRONT = {
  confetti(c, C, { clock }) {
    for (const p of PIECES) {
      const k = (clock - p.start) / p.fall;
      if (k <= 0 || k >= 1) continue;
      c.save();
      c.globalAlpha *= Math.min(1, (1 - k) * 5, k * 8);
      c.translate(p.x + Math.sin(k * 7 + p.spin) * p.swing, -6 + k * (GROUND + 8));
      c.rotate(k * p.spin * 2);
      c.scale(1, 0.35 + 0.65 * Math.abs(Math.cos(k * p.spin * 3)));
      box(c, -p.long / 2, -2, p.long, 4, 1.2, C.confetti[p.tone]);
      c.restore();
    }
  },
  sleep(c, C, { clock }) {
    c.lineCap = 'round';
    for (let i = 0; i < 3; i++) {
      const k = (clock / 4.6 + i / 3) % 1, size = 4 + 6 * k;
      c.save();
      c.globalAlpha *= Math.min(1, k * 5, (1 - k) * 3);
      c.translate(142 + 16 * k + 3 * Math.sin(k * 6), 66 - 44 * k);
      c.rotate(0.12);
      c.beginPath(); c.moveTo(-size / 2, -size / 2); c.lineTo(size / 2, -size / 2); c.lineTo(-size / 2, size / 2); c.lineTo(size / 2, size / 2);
      c.strokeStyle = C.soft; c.lineWidth = 1.8 + k; c.stroke();
      c.restore();
    }
  },
  ledge(c, C) {
    box(c, 0, 128, 200, 72, 0, C.ledge);
    box(c, 0, 128, 200, 2.4, 0, C.ledgeEdge);
  }
};

// Solid scenery comes in from the side, like a set on a stage: [x, y] where it waits. Light things simply fade.
const WINGS = { chair: [-130, 0], door: [0, -190], window: [70, 0] };

// Each prop brings its own clock (seconds into its clip). pace is the ground speed in units per second.
export function drawProps(c, layer, props, theme, pace) {
  const set = layer === 'back' ? BACK : FRONT;
  for (const prop of props) {
    if (!set[prop.name]) continue;
    const wing = WINGS[prop.name], away = 1 - prop.show;
    c.save();
    c.lineJoin = 'round';
    if (wing) c.translate(wing[0] * away * (prop.turn < 0 ? -1 : 1), wing[1] * away);
    else c.globalAlpha = prop.show;
    set[prop.name](c, PALETTE[theme], { ...prop, pace });
    c.restore();
  }
}
