// Every text of the pages that does not come from the host, in both languages.

const plurals = { en: new Intl.PluralRules('en'), ar: new Intl.PluralRules('ar') };
const count = (lang, n, forms) => (forms[plurals[lang].select(n)] ?? forms.other).replace('#', n);

const enMin = n => count('en', n, { one: '1 minute', other: '# minutes' });
const arMin = n => count('ar', n, { one: 'دقيقة', two: 'دقيقتين', few: '# دقائق', other: '# دقيقة' });
const arSec = n => count('ar', n, { one: 'ثانية', two: 'ثانيتين', few: '# ثوانٍ', other: '# ثانية' });
const arBreaks = n => count('ar', n, { zero: 'لا استراحات', one: 'استراحة واحدة', two: 'استراحتان', few: '# استراحات', other: '# استراحة' });
const arDays = n => count('ar', n, { zero: '0 يوم', one: 'يوم واحد', two: 'يومان', few: '# أيام', other: '# يومًا' });

// "2026-03-02T14:30" as "14:30" today and "Mon 14:30" on another day.
function moment(lang, stamp) {
  const at = new Date(stamp), today = at.toDateString() === new Date().toDateString();
  return new Intl.DateTimeFormat(LOCALE[lang], { hour: 'numeric', minute: '2-digit', ...(!today && { weekday: 'long' }) }).format(at);
}

export const LOCALE = { en: 'en', ar: 'ar-EG-u-nu-latn' };

export const WORDS = {
  en: {
    card: {
      stretch: 'Time to unwind?',
      walk: 'Time for a little walk?',
      about: (screen, minutes) => (screen ? `${screen} min at the screen. ${minutes} min reset.` : `A ${minutes} minute reset.`),
      start: 'Start',
      snooze: n => `Snooze ${n} min`,
      snoozeMore: 'Other snooze times',
      snoozeFor: 'Remind me in',
      snoozeOption: n => `${n} min`,
      place: (n, total) => `${n} of ${total}`,
      paused: 'Paused',
      pausedHelp: 'Take your time. Press play to carry on.',
      away: 'Welcome back',
      awayHelp: 'We stopped while you were away. Press play to carry on.',
      pause: 'Pause',
      resume: 'Resume',
      previous: 'Previous exercise',
      next: 'Skip this exercise',
      howTo: 'How to do it',
      close: 'Close',
      done: 'Nice work!',
      nothingDone: 'Maybe next time',
      doneHelp: (n, seconds) => (n ? `${n === 1 ? 'One exercise' : `${n} exercises`}, ${seconds < 60 ? `${seconds} seconds` : enMin(Math.round(seconds / 60))}. Your body says thanks.` : 'Your next break will come by later.'),
      today: n => `${n} today`,
      streak: n => (n === 1 ? 'Day 1 of a streak' : `${n} days in a row`)
    },
    sections: { schedule: 'Schedule', exercises: 'Exercises', look: 'Look and sound', cast: 'Characters', history: 'History', about: 'About' },
    navigation: 'Settings sections',
    status: {
      break: () => ['A break is on', 'Have a look at the corner of your screen.'],
      paused: s => ['Taking it easy', `Reminders are paused until ${moment('en', s.until)}.`],
      off: () => ['Reminders are off', 'You can still take a break whenever you like.'],
      empty: () => ['Nothing to do', 'Every exercise is switched off. Turn one on under Exercises.'],
      outsideHours: s => ['Off the clock', `Reminders start again ${moment('en', s.until)}.`],
      waiting: s => ['Waiting for a good moment', { fullscreen: 'A full-screen app is open.', presentation: 'You are presenting.', call: 'You are on a call.' }[s.reason]],
      snoozed: s => ['Snoozed', `Back in ${enMin(s.minutes)}.`],
      counting: s => (s.minutes < 1 ? ['A break is about to start', 'Finish your thought.'] : [`Next break in ${s.minutes} min`, 'Counting only the time you are at the screen.'])
    },
    welcome: name => [`Hi, I'm ${name}!`, 'I live in the tray, next to the clock. Every now and then I pop up with a short stretch. I start with Windows, and you can change that below.'],
    tasks: { takeBreak: 'Take a break', pauseHour: 'Pause 1 hour', pauseUntilTomorrow: 'Until tomorrow', resume: 'Resume reminders' },
    fields: {
      reminders: ['Remind me to take breaks', ''],
      intervalMin: ['Time between breaks', 'Active minutes at the screen'],
      idleResetMin: ['Being away counts as a break after', 'The time starts over when you come back'],
      snoozeMin: ['Snooze button', 'How long it holds me back'],
      smartPause: ['Wait for a good moment', 'Stay quiet during calls, presentations and full screen'],
      workHours: ['Only during work hours', ''],
      startWithWindows: ['Start with Windows', 'And come back by itself if something closes it'],
      hours: ['Hours', ''],
      days: ['Days', ''],
      routineMin: ['Length of a break', 'The exercises take turns, so breaks differ'],
      walkEvery: ['Take a walk', 'Instead of stretching at the desk'],
      language: ['Language', ''],
      theme: ['Theme', ''],
      sound: ['Chimes', 'A soft sound when you change sides and when you are done'],
      corner: ['Corner of the screen', 'Where the card shows up']
    },
    groups: { reminders: 'Reminders', hours: 'When', routine: 'Routine', exercises: 'Your exercises', appearance: 'Appearance', card: 'Card' },
    exercisesHint: 'Drag to change the order, or focus a handle and use the arrow keys.',
    walkHint: 'Used for walk breaks',
    seconds: n => (n < 60 ? `${n} seconds` : enMin(Math.round(n / 60))),
    move: title => `Move ${title}`,
    moved: (title, place, total) => `${title}: ${place} of ${total}`,
    unit: 'min', less: 'Less', more: 'More', from: 'From', to: 'to',
    minutes: n => `${n} min`,
    walkOptions: n => (n === 0 ? 'Never' : n === 1 ? 'Every break' : `Every ${n} breaks`),
    language: { system: 'Same as Windows', en: 'English', ar: 'العربية' },
    theme: { system: 'Same as Windows', light: 'Light', dark: 'Dark' },
    corner: { topLeft: 'Top left', topRight: 'Top right', bottomLeft: 'Bottom left', bottomRight: 'Bottom right' },
    listen: 'Listen',
    areas: { neck: 'Neck', shoulders: 'Shoulders', chest: 'Chest', back: 'Back', wrists: 'Wrists', eyes: 'Eyes', walk: 'Legs', body: 'Whole body' },
    cast: {
      pick: 'Who shows up for your breaks?',
      toni: ['Toni', 'Rigatoni. Short, sturdy and always up for a stretch.'],
      sammy: ['Sammy', 'Spaghetti. Tall, relaxed and never quite untangled.'],
      moves: 'Their moves',
      movesHint: 'Pick one to see it.',
      poses: { idle: 'Hanging out', wave: 'Hello', walk: 'Walk', celebrate: 'Hooray', sleepy: 'Nap', peek: 'Peek', rollBack: 'Shoulder roll', neckRight: 'Neck side', trapRight: 'Neck, with hand', tuckIn: 'Chin tuck', doorLean: 'Doorway', seatArch: 'Back arch', twistRight: 'Twist', lookFar: 'Look far', wristRight: 'Wrist' }
    },
    history: {
      streak: 'Days in a row', today: 'Breaks today', week: 'Minutes this week',
      chart: 'The last 7 days', taken: 'Taken', left: 'Skipped or missed',
      day: (date, d) => `${date}: ${d.taken} taken, ${d.left} skipped or missed`,
      empty: 'Nothing here yet', emptyHelp: 'Take your first break and it will show up here.'
    },
    about: {
      line: version => `Version ${version}`,
      privacy: ['Private by design', 'No account, no tracking, nothing loaded from the internet. Everything stays on this computer.'],
      folder: ['Your files', 'Settings, exercises, history and the log. The exercises are a text file you can edit.', 'Open folder'],
      restore: ['Original exercises', 'Brings the original list back. Yours is kept as a backup.', 'Restore', 'Yes, restore'],
      api: ['For scripts and Claude Code', port => `Noodle listens on 127.0.0.1:${port}, for programs on this computer only.`]
    },
    problems: { hours: 'Pick two different times.', days: 'Keep at least one day.', other: 'That did not work. Nothing was changed.' },
    notices: {
      fileReset: n => `${n.file} was damaged, so the defaults are in use. The old file is kept as ${n.kept}.`,
      settingsReset: n => `Some saved settings made no sense and went back to their defaults: ${n.keys.join(', ')}.`,
      exercisesUnreadable: n => `exercises.json has a typo, so the original exercises are in use. ${n.reason}`,
      exercisesSkipped: n => `Some exercises were left out. ${n.problems.map(p => `${p.entry}: ${p.reason}`).join('. ')}`,
      cardFailed: () => 'The last break card could not be shown. If this keeps happening, restart Noodle.',
      saveFailed: n => `${n.file} could not be saved. ${n.reason}`,
      portInUse: n => `Another program uses port ${n.port}, so scripts and Claude Code cannot reach Noodle. Reminders work as usual.`
    }
  },
  ar: {
    card: {
      stretch: 'جاهز لاستراحة قصيرة؟',
      walk: 'ما رأيك في جولة قصيرة؟',
      about: (screen, minutes) => (screen ? `${arMin(screen)} أمام الشاشة. الاستراحة ${arMin(minutes)}.` : `استراحة لمدة ${arMin(minutes)}.`),
      start: 'ابدأ',
      snooze: n => `ذكّرني بعد ${arMin(n)}`,
      snoozeMore: 'أوقات أخرى للتذكير',
      snoozeFor: 'ذكّرني بعد',
      snoozeOption: n => arMin(n),
      place: (n, total) => `${n} من ${total}`,
      paused: 'توقف مؤقت',
      pausedHelp: 'خذ وقتك، واضغط زر التشغيل لتكمل.',
      away: 'أهلًا بعودتك',
      awayHelp: 'توقفنا حتى ترجع. اضغط زر التشغيل لتكمل.',
      pause: 'إيقاف مؤقت',
      resume: 'متابعة',
      previous: 'التمرين السابق',
      next: 'تخطي هذا التمرين',
      howTo: 'طريقة التمرين',
      close: 'إغلاق',
      done: 'أحسنت!',
      nothingDone: 'نراك المرة القادمة',
      doneHelp: (n, seconds) => (n ? `${count('ar', n, { one: 'تمرين واحد', two: 'تمرينان', few: '# تمارين', other: '# تمرينًا' })} في ${seconds < 60 ? arSec(seconds) : arMin(Math.round(seconds / 60))}. جسمك يشكرك.` : 'سنذكّرك بالاستراحة التالية لاحقًا.'),
      today: n => `اليوم: ${n}`,
      streak: n => (n === 1 ? 'أول يوم في السلسلة' : `${arDays(n)} بلا انقطاع`)
    },
    sections: { schedule: 'المواعيد', exercises: 'التمارين', look: 'المظهر والصوت', cast: 'الشخصيات', history: 'السجل', about: 'عن نودل' },
    navigation: 'أقسام الإعدادات',
    status: {
      break: () => ['وقت الاستراحة الآن', 'ستجد البطاقة في ركن الشاشة.'],
      paused: s => ['وقت هادئ', `التذكير متوقف حتى ${moment('ar', s.until)}.`],
      off: () => ['التذكير مغلق', 'يمكنك أخذ استراحة في أي وقت.'],
      empty: () => ['لا توجد تمارين', 'كل التمارين مغلقة. شغّل واحدًا منها من قسم التمارين.'],
      outsideHours: s => ['خارج وقت العمل', `يعود التذكير ${moment('ar', s.until)}.`],
      waiting: s => ['في انتظار وقت مناسب', { fullscreen: 'هناك برنامج يملأ الشاشة.', presentation: 'أنت في عرض تقديمي.', call: 'أنت في مكالمة.' }[s.reason]],
      snoozed: s => ['تأجلت الاستراحة', `سأعود بعد ${arMin(s.minutes)}.`],
      counting: s => (s.minutes < 1 ? ['الاستراحة على وشك البدء', 'أكمل فكرتك أولًا.'] : [`الاستراحة التالية بعد ${arMin(s.minutes)}`, 'نحسب فقط الوقت الذي تقضيه أمام الشاشة.'])
    },
    welcome: name => [`أهلًا، أنا ${name}!`, 'مكاني بجوار الساعة أسفل الشاشة، وسأظهر من وقت لآخر بتمرين قصير. أعمل تلقائيًا مع Windows، ويمكنك تغيير ذلك من الأسفل.'],
    tasks: { takeBreak: 'استراحة الآن', pauseHour: 'إيقاف لمدة ساعة', pauseUntilTomorrow: 'حتى الغد', resume: 'تشغيل التذكير' },
    fields: {
      reminders: ['ذكّرني بالاستراحة', ''],
      intervalMin: ['الوقت بين الاستراحات', 'دقائق العمل الفعلية أمام الشاشة'],
      idleResetMin: ['الابتعاد يُحسب استراحة بعد', 'يبدأ العد من جديد عندما ترجع'],
      snoozeMin: ['زر التأجيل', 'مدة التأجيل عند الضغط عليه'],
      smartPause: ['انتظر الوقت المناسب', 'بلا إزعاج أثناء المكالمات والعروض وملء الشاشة'],
      workHours: ['في وقت العمل فقط', ''],
      startWithWindows: ['التشغيل مع Windows', 'ويعود وحده إذا أُغلق بالخطأ'],
      hours: ['الساعات', ''],
      days: ['الأيام', ''],
      routineMin: ['مدة الاستراحة', 'تتبدل التمارين فتختلف كل استراحة'],
      walkEvery: ['جولة مشي', 'بدلًا من تمارين المكتب'],
      language: ['اللغة', ''],
      theme: ['الألوان', ''],
      sound: ['التنبيه الصوتي', 'نغمة هادئة عند تبديل الجهة وعند الانتهاء'],
      corner: ['ركن الشاشة', 'مكان ظهور البطاقة']
    },
    groups: { reminders: 'التذكير', hours: 'متى', routine: 'الاستراحة', exercises: 'تمارينك', appearance: 'المظهر', card: 'البطاقة' },
    exercisesHint: 'اسحب لتغيير الترتيب، أو اختر المقبض واستخدم الأسهم.',
    walkHint: 'لاستراحات المشي',
    seconds: n => (n < 60 ? arSec(n) : arMin(Math.round(n / 60))),
    move: title => `نقل ${title}`,
    moved: (title, place, total) => `${title}: ${place} من ${total}`,
    unit: 'د', less: 'أقل', more: 'أكثر', from: 'من', to: 'إلى',
    minutes: n => arMin(n),
    walkOptions: n => (n === 0 ? 'أبدًا' : n === 1 ? 'كل استراحة' : `كل ${arBreaks(n).replace('استراحتان', 'استراحتين')}`),
    language: { system: 'مثل Windows', en: 'English', ar: 'العربية' },
    theme: { system: 'مثل Windows', light: 'فاتح', dark: 'داكن' },
    corner: { topLeft: 'أعلى اليسار', topRight: 'أعلى اليمين', bottomLeft: 'أسفل اليسار', bottomRight: 'أسفل اليمين' },
    listen: 'استمع',
    areas: { neck: 'الرقبة', shoulders: 'الكتفان', chest: 'الصدر', back: 'الظهر', wrists: 'الرسغان', eyes: 'العينان', walk: 'الساقان', body: 'الجسم كله' },
    cast: {
      pick: 'من يرافقك في الاستراحة؟',
      toni: ['توني', 'ريجاتوني. قصير ومتين ومستعد دائمًا للتمرين.'],
      sammy: ['سامي', 'سباغيتي. طويل وهادئ، وخيوطه متشابكة قليلًا.'],
      moves: 'الحركات',
      movesHint: 'اختر حركة لتشاهدها.',
      poses: { idle: 'وقفة هادئة', wave: 'أهلًا', walk: 'المشي', celebrate: 'فرحة', sleepy: 'غفوة', peek: 'نظرة خاطفة', rollBack: 'تدوير الكتفين', neckRight: 'جانب الرقبة', trapRight: 'الرقبة باليد', tuckIn: 'سحب الذقن', doorLean: 'عند الباب', seatArch: 'تقويس الظهر', twistRight: 'لفّ الجذع', lookFar: 'نظرة بعيدة', wristRight: 'الرسغ' }
    },
    history: {
      streak: 'أيام على التوالي', today: 'استراحات اليوم', week: 'دقائق هذا الأسبوع',
      chart: 'آخر 7 أيام', taken: 'تمت', left: 'فاتت أو تخطيتها',
      day: (date, d) => `${date}: تمت ${d.taken}، وفات ${d.left}`,
      empty: 'لا شيء هنا بعد', emptyHelp: 'خذ أول استراحة وستظهر هنا.'
    },
    about: {
      line: version => `الإصدار ${version}`,
      privacy: ['خصوصيتك محفوظة', 'بلا حساب ولا تتبع ولا تحميل من الإنترنت. كل شيء يبقى على هذا الكمبيوتر.'],
      folder: ['ملفاتك', 'الإعدادات والتمارين والسجل. التمارين في ملف نصي يمكنك تعديله.', 'افتح المجلد'],
      restore: ['التمارين الأصلية', 'يعيد القائمة الأصلية ويحتفظ بنسخة من قائمتك.', 'استعادة', 'نعم، استعدها'],
      api: ['للبرامج و Claude Code', port => `يستقبل نودل الأوامر على \u2066127.0.0.1:${port}\u2069 من برامج هذا الكمبيوتر فقط.`]
    },
    problems: { hours: 'اختر وقتين مختلفين.', days: 'اترك يومًا واحدًا على الأقل.', other: 'لم ينجح ذلك، ولم يتغير شيء.' },
    notices: {
      fileReset: n => `الملف ${n.file} تالف، لذلك نستخدم القيم الأصلية. النسخة القديمة محفوظة باسم ${n.kept}.`,
      settingsReset: n => `بعض الإعدادات المحفوظة غير صالحة وعادت إلى قيمها الأصلية: ${n.keys.join('، ')}.`,
      exercisesUnreadable: n => `في الملف exercises.json خطأ كتابي، لذلك نستخدم التمارين الأصلية. ${n.reason}`,
      exercisesSkipped: n => `لم نستطع قراءة بعض التمارين. ${n.problems.map(p => `${p.entry}: ${p.reason}`).join('. ')}`,
      cardFailed: () => 'لم نتمكن من عرض آخر بطاقة استراحة. إذا تكرر ذلك فأعد تشغيل نودل.',
      saveFailed: n => `لم نتمكن من حفظ الملف ${n.file}. ${n.reason}`,
      portInUse: n => `يستخدم برنامج آخر المنفذ ${n.port}، لذلك لا تصل أوامر البرامج و Claude Code إلى نودل. التذكير يعمل كالمعتاد.`
    }
  }
};
