// The controls of the Settings window. Each builder returns { element, update(value) }; `save(value)` may reject.
import { el, icon } from './parts.js';

/** Calls save and shows `problem` under the row if the host refuses the value. */
async function attempt(row, save, value, problem) {
  row.querySelector('.problem')?.remove();
  try {
    await save(value);
    return true;
  } catch {
    row.append(el('p', { class: 'problem', role: 'alert', text: problem }));
    return false;
  }
}

/** A line with a name, an explanation and one control. `make(change)` builds the control. */
export function row(id, [name, hint], make, save, problem, wrap) {
  const element = el('div', { class: `row${wrap ? ' wrap' : ''}` }), label = `${id}-name`;
  let current;
  const control = make(async value => {
    if (!await attempt(element, save, value, problem)) control.update(current);
  });
  control.element.setAttribute('aria-labelledby', label);
  control.element.id = id;
  element.append(el('div', { class: 'name' }, el('b', { id: label, text: name }), ...(hint ? [el('small', { text: hint })] : [])), control.element);
  return { element, update: value => { current = value; control.update(value); } };
}

export const toggle = () => change => {
  const element = el('input', { type: 'checkbox', role: 'switch', class: 'switch', onchange: () => change(element.checked) });
  return { element, update: on => { element.checked = on; } };
};

/** One of a few values. `options` is a list of [value, text]. */
export const segments = (name, options) => change => {
  const inputs = options.map(([value]) => el('input', { type: 'radio', name, value, onchange: () => change(value) }));
  const element = el('div', { class: 'segments', role: 'radiogroup' }, ...options.map(([, text], i) => el('label', {}, inputs[i], el('span', { text }))));
  return { element, update: value => options.forEach(([option], i) => { inputs[i].checked = option === value; }) };
};

/** One of many values. A saved value that is not in the list is added to it. */
export const choice = (values, name) => change => {
  const element = el('select', { onchange: () => change(Number(element.value)) });
  return {
    element,
    update(value) {
      const all = [...new Set([...values, value])].sort((a, b) => a - b);
      if (element.length !== all.length) element.replaceChildren(...all.map(v => el('option', { value: v, text: name(v) })));
      element.value = value;
    }
  };
};

/** A number with − and +. */
export const stepper = ({ min, max, step, unit, less, more }) => change => {
  let timer = 0;
  const clamp = value => Math.min(max, Math.max(min, Math.round(value)));
  const input = el('input', { type: 'number', min, max, step: 1, onchange: () => commit(Number.isFinite(input.valueAsNumber) ? input.valueAsNumber : min) });
  function commit(value) {
    clearTimeout(timer);
    input.value = clamp(value);
    // Quick clicks become one change.
    timer = setTimeout(() => { timer = 0; change(input.valueAsNumber); }, 250);
  }
  // From 32, + goes to 35 and − to 30.
  const move = way => commit((way > 0 ? Math.floor(input.valueAsNumber / step) + 1 : Math.ceil(input.valueAsNumber / step) - 1) * step);
  const button = (name, label, way) => el('button', { class: 'round', 'aria-label': label, title: label, onclick: () => move(way) }, icon(name));
  const element = el('div', { class: 'stepper', role: 'group' }, button('minus', less, -1), input, el('span', { text: unit }), button('plus', more, 1));
  return {
    element,
    update(value) {
      input.setAttribute('aria-labelledby', element.getAttribute('aria-labelledby') ?? '');
      if (!timer && !(document.activeElement === input && input.value === '')) input.value = value;
    }
  };
};

export const times = ({ from, to }) => change => {
  const field = (key, label) => el('input', { type: 'time', 'aria-label': label, required: true, onchange: ({ target }) => { if (target.value) change({ [key]: target.value }); } });
  const start = field('start', from), end = field('end', to);
  return { element: el('div', { class: 'times', role: 'group' }, start, el('span', { text: to }), end), update: hours => { start.value = hours.start; end.value = hours.end; } };
};

/** Weekdays as toggles. `order` lists them as 0 (Sunday) to 6, `names` is indexed the same way. */
export const weekdays = (order, names) => change => {
  const inputs = order.map(day => el('input', { type: 'checkbox', 'aria-label': names.long[day], onchange: () => change(order.filter((_, i) => inputs[i].checked).sort()) }));
  const element = el('div', { class: 'days', role: 'group' }, ...order.map((day, i) => el('label', {}, inputs[i], el('span', { text: names.short[day] }))));
  return { element, update: days => order.forEach((day, i) => { inputs[i].checked = days.includes(day); }) };
};

/** A small screen with a card in each corner. */
export const corners = names => change => {
  const inputs = Object.entries(names).map(([value, title]) => el('input', { type: 'radio', name: 'corner', value, title, 'aria-label': title, onchange: () => change(value) }));
  const element = el('div', { class: 'screen', role: 'radiogroup' }, ...inputs.map(input => el('label', { class: input.value }, input, el('span'))));
  return { element, update: value => inputs.forEach(input => { input.checked = input.value === value; }) };
};

const EDGE = 48; // Pixels from the edge of the page where dragging starts to scroll

/**
 * Lets the user sort the elements in `list` by dragging their `.grip` or with the arrow keys on it.
 * `moved(element)` runs after each finished move.
 */
export function sortable(list, moved) {
  const items = () => [...list.children].filter(child => child.dataset.sort);
  let held = null;

  function place(y) {
    held.y = y;
    const { element, offset } = held, all = items(), at = all.indexOf(element);
    element.style.transform = '';
    const top = y - offset, middle = top + element.offsetHeight / 2;
    const before = all[at - 1]?.getBoundingClientRect(), after = all[at + 1]?.getBoundingClientRect();
    // The neighbour moves, not the held element: moving that one would end the drag.
    if (before && middle < before.top + before.height / 2) element.after(all[at - 1]);
    else if (after && middle > after.top + after.height / 2) element.before(all[at + 1]);
    element.style.transform = `translateY(${top - element.getBoundingClientRect().top}px)`;
  }

  function drop() {
    if (!held) return;
    const { element, scroll } = held;
    clearInterval(scroll);
    held = null;
    element.classList.remove('held');
    element.style.transform = '';
    moved(element);
  }

  list.addEventListener('pointerdown', event => {
    const grip = event.target.closest('.grip'), element = grip?.closest('[data-sort]');
    if (!element || held || event.button !== 0) return;
    grip.setPointerCapture(event.pointerId);
    const page = list.closest('main'), box = page.getBoundingClientRect();
    held = {
      element, y: event.clientY, offset: event.clientY - element.getBoundingClientRect().top,
      scroll: setInterval(() => {
        const way = held.y < box.top + EDGE ? -1 : held.y > box.bottom - EDGE ? 1 : 0;
        if (way) { page.scrollBy(0, way * 8); place(held.y); }
      }, 16)
    };
    element.classList.add('held');
  });
  list.addEventListener('pointermove', event => { if (held) place(event.clientY); });
  for (const end of ['pointerup', 'pointercancel', 'lostpointercapture']) list.addEventListener(end, drop);
  list.addEventListener('keydown', event => {
    const way = { ArrowUp: -1, ArrowDown: 1 }[event.key], element = event.target.closest('.grip')?.closest('[data-sort]');
    if (!way || !element) return;
    event.preventDefault();
    const all = items(), other = all[all.indexOf(element) + way];
    if (!other) return;
    other[way < 0 ? 'before' : 'after'](element);
    event.target.focus();
    moved(element);
  });
}
