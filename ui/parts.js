// Small pieces both pages use.

/** Creates an element. Properties whose name starts with "on" are listeners, text and class are shortcuts, the rest are attributes. */
export function el(tag, { text, class: name, ...rest } = {}, ...children) {
  const node = document.createElement(tag);
  if (name) node.className = name;
  if (text !== undefined) node.textContent = text;
  for (const [key, value] of Object.entries(rest)) {
    if (key.startsWith('on')) node.addEventListener(key.slice(2), value);
    else if (value === true) node.setAttribute(key, '');
    else if (value !== false && value !== undefined) node.setAttribute(key, value);
  }
  node.append(...children);
  return node;
}

// Drawn on a 20 x 20 grid with a 1.75 line. The names in FLIPPED point along the reading direction.
const ICONS = {
  close: 'M5.5 5.5l9 9M14.5 5.5l-9 9',
  pause: 'M7.2 5v10M12.8 5v10',
  play: 'M7 4.9v10.2l8-5.1z',
  next: 'M5.5 5.2v9.6l7-4.8zM14.7 5.2v9.6',
  previous: 'M14.5 5.2v9.6l-7-4.8zM5.3 5.2v9.6',
  help: 'M7.6 7.7a2.5 2.5 0 1 1 3.7 2.2c-.8.45-1.3.95-1.3 1.9M10 14.6v.05',
  more: 'M6 8l4 4 4-4',
  check: 'M4.8 10.4l3.4 3.4 7-7.4',
  flame: 'M10 2.8c.6 2.9 4.6 4.5 4.6 8.8a4.6 4.6 0 0 1-9.2 0c0-1.7.8-2.9 1.8-3.9.2 1.2.7 1.8 1.4 2.1-.2-2.6.3-5 1.4-7z',
  grip: 'M7.5 5.5v.05M12.5 5.5v.05M7.5 10v.05M12.5 10v.05M7.5 14.5v.05M12.5 14.5v.05',
  minus: 'M5 10h10',
  plus: 'M5 10h10M10 5v10',
  schedule: 'M10 3.2a6.8 6.8 0 1 0 0 13.6a6.8 6.8 0 1 0 0-13.6M10 6.4v3.8l2.5 1.5',
  exercises: 'M10 3.6a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0-3M3.8 6.8L10 9.2l6.2-2.4M10 9.2v3M10 12.2l-3.2 4.6M10 12.2l3.2 4.6',
  look: 'M10 3.2a6.8 6.8 0 0 0 0 13.6c1.3 0 1.7-.9 1.3-1.8-.6-1.3.2-2.4 1.6-2.4h1.5c1.5 0 2.4-1 2.4-2.6 0-3.8-3-6.8-6.8-6.8M6.5 9.5v.05M8.7 6.5v.05M12.3 6.7v.05',
  cast: 'M10 3.2a6.8 6.8 0 1 0 0 13.6a6.8 6.8 0 1 0 0-13.6M7.6 8.3v.05M12.4 8.3v.05M7 11.6c1.6 2 4.4 2 6 0',
  history: 'M4.5 16V11M8.2 16V7.5M11.9 16V9.5M15.6 16V4.5',
  about: 'M10 3.2a6.8 6.8 0 1 0 0 13.6a6.8 6.8 0 1 0 0-13.6M10 9.3v4M10 6.6v.05',
  sound: 'M4 8v4h2.5L10 15V5L6.5 8zM12.7 7.7a3.3 3.3 0 0 1 0 4.6M14.8 5.6a6.2 6.2 0 0 1 0 8.8',
  notice: 'M10 4.2l6.5 11.3h-13zM10 8.6v3.2M10 13.5v.05'
};
const FLIPPED = new Set(['next', 'previous']);
const SOLID = new Set(['play', 'next', 'previous']);

export function icon(name) {
  const make = tag => document.createElementNS('http://www.w3.org/2000/svg', tag);
  const svg = make('svg'), path = make('path');
  svg.setAttribute('viewBox', '0 0 20 20');
  svg.setAttribute('class', `icon${FLIPPED.has(name) ? ' flip' : ''}${SOLID.has(name) ? ' solid' : ''}`);
  svg.setAttribute('aria-hidden', 'true');
  path.setAttribute('d', ICONS[name]);
  svg.append(path);
  return svg;
}

export function applyLook({ lang, dir, theme }) {
  Object.assign(document.documentElement, { lang, dir });
  document.documentElement.dataset.theme = theme;
}

export const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');

/** Lets an element rise into place. Only opacity and transform move. */
export function appear(element, distance = 5) {
  if (reducedMotion.matches) return;
  element.animate([{ opacity: 0, transform: `translateY(${distance}px)` }, { opacity: 1, transform: 'none' }], { duration: 220, easing: 'cubic-bezier(.2,.7,.3,1)' });
}
