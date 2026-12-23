import { connectSettings } from './host.js';

const FIELDS = {
  intervalMin: { en: 'Minutes between breaks', ar: 'الدقائق بين الاستراحات' },
  reminders: { en: 'Remind me', ar: 'ذكّرني' },
  sound: { en: 'Sound', ar: 'الصوت' },
  smartPause: { en: 'Wait during calls and full screen', ar: 'الانتظار أثناء المكالمات وملء الشاشة' }
};
const START = { en: 'Start with Windows', ar: 'البدء مع Windows' };
const TASKS = { takeBreak: { en: 'Take a break now', ar: 'خذ استراحة الآن' }, openFolder: { en: 'Open the data folder', ar: 'افتح مجلد البيانات' } };
let host;

function field(label, value, save) {
  const row = document.createElement('label'), input = document.createElement('input');
  if (typeof value === 'boolean') Object.assign(input, { type: 'checkbox', checked: value });
  else Object.assign(input, { type: 'number', value });
  input.onchange = async () => {
    try {
      await save(input.type === 'checkbox' ? input.checked : input.valueAsNumber);
      input.setCustomValidity('');
    } catch (reason) {
      input.setCustomValidity(reason);
      input.reportValidity();
    }
  };
  row.append(input, label);
  return row;
}

function draw({ look, settings, startWithWindows, exercises, notices }) {
  Object.assign(document.documentElement, { lang: look.lang, dir: look.dir });
  document.documentElement.dataset.theme = look.theme;
  document.getElementById('notices').replaceChildren(...notices.map(notice => {
    const item = document.createElement('li');
    item.textContent = Object.values(notice).map(value => (typeof value === 'object' ? JSON.stringify(value) : value)).join(': ');
    return item;
  }));
  document.getElementById('tasks').replaceChildren(...Object.entries(TASKS).map(([task, label]) => {
    const button = document.createElement('button');
    button.textContent = label[look.lang];
    button.onclick = () => host.run(task);
    return button;
  }));
  document.getElementById('form').replaceChildren(
    ...Object.entries(FIELDS).map(([key, label]) => field(label[look.lang], settings[key], value => host.set({ [key]: value }))),
    field(START[look.lang], startWithWindows, on => host.startWithWindows(on)),
    ...exercises.map(({ id, title, on }) => field(title, on, value => host.set({ exercises: { [id]: value } })))
  );
}

host = await connectSettings(draw);
