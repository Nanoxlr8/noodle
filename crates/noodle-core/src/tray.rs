//! What the tray says: the tooltip and the menu, in the user's language.

use crate::protocol::Status;
use crate::scheduler::Busy;
use crate::text::Lang;

/// The texts and states of the tray menu. The menu always has the same entries, so it can be
/// updated in place, even while it is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayView {
    pub tooltip: String,
    /// Shown at the top of the menu, not clickable.
    pub status: String,
    pub take_break: &'static str,
    pub pause_hour: &'static str,
    pub pause_day: &'static str,
    pub resume: &'static str,
    pub settings: &'static str,
    pub quit: &'static str,
    pub can_take_break: bool,
    pub can_pause: bool,
    pub can_resume: bool,
}

impl TrayView {
    pub fn new(status: &Status, lang: Lang) -> TrayView {
        let line = describe(status, lang);
        let pick = |en: &'static str, ar: &'static str| if lang == Lang::Ar { ar } else { en };
        TrayView {
            tooltip: format!("Noodle\n{line}"),
            status: line,
            take_break: pick("Take a break now", "خذ استراحة الآن"),
            pause_hour: pick("Pause for 1 hour", "إيقاف مؤقت لساعة"),
            pause_day: pick("Pause until tomorrow", "إيقاف مؤقت حتى الغد"),
            resume: pick("Resume reminders", "استئناف التذكير"),
            settings: pick("Settings…", "الإعدادات…"),
            quit: pick("Quit Noodle", "إنهاء Noodle"),
            can_take_break: !matches!(status, Status::Break | Status::Empty),
            can_pause: !matches!(status, Status::Paused { .. } | Status::Off),
            can_resume: matches!(status, Status::Paused { .. }),
        }
    }
}

fn describe(status: &Status, lang: Lang) -> String {
    // "2026-03-02T14:30" -> "14:30"
    let clock = |until: &str| until.rsplit('T').next().unwrap_or(until).to_string();
    match (status, lang) {
        (Status::Break, Lang::En) => "Break in progress".into(),
        (Status::Break, Lang::Ar) => "الاستراحة جارية".into(),
        (Status::Paused { until }, Lang::En) => format!("Paused until {}", clock(until)),
        (Status::Paused { until }, Lang::Ar) => format!("متوقف حتى {}", clock(until)),
        (Status::Off, Lang::En) => "Reminders are off".into(),
        (Status::Off, Lang::Ar) => "التذكير متوقف".into(),
        (Status::Empty, Lang::En) => "All exercises are switched off".into(),
        (Status::Empty, Lang::Ar) => "كل التمارين متوقفة".into(),
        (Status::OutsideHours { until }, Lang::En) => format!("Outside work hours, back at {}", clock(until)),
        (Status::OutsideHours { until }, Lang::Ar) => format!("خارج ساعات العمل، يعود عند {}", clock(until)),
        (Status::Waiting { reason: Busy::Call }, Lang::En) => "Waiting for your call to end".into(),
        (Status::Waiting { reason: Busy::Call }, Lang::Ar) => "بانتظار انتهاء المكالمة".into(),
        (Status::Waiting { reason: Busy::Presentation }, Lang::En) => "Waiting for your presentation to end".into(),
        (Status::Waiting { reason: Busy::Presentation }, Lang::Ar) => "بانتظار انتهاء العرض".into(),
        (Status::Waiting { reason: Busy::Fullscreen }, Lang::En) => "Waiting for the full-screen app".into(),
        (Status::Waiting { reason: Busy::Fullscreen }, Lang::Ar) => "بانتظار إغلاق ملء الشاشة".into(),
        (Status::Snoozed { minutes }, Lang::En) => format!("Snoozed for {minutes} min"),
        (Status::Snoozed { minutes }, Lang::Ar) => format!("تذكير بعد {}", minutes_ar(*minutes)),
        (Status::Counting { minutes }, Lang::En) => format!("Next break in {minutes} min"),
        (Status::Counting { minutes }, Lang::Ar) => format!("الاستراحة القادمة بعد {}", minutes_ar(*minutes)),
    }
}

fn minutes_ar(count: u32) -> String {
    match count {
        0 | 1 => "دقيقة".into(),
        2 => "دقيقتين".into(),
        _ if (3..=10).contains(&(count % 100)) => format!("{count} دقائق"),
        _ => format!("{count} دقيقة"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_follows_the_status() {
        let view = TrayView::new(&Status::Paused { until: "2026-03-02T14:30".into() }, Lang::En);
        assert_eq!((view.status.as_str(), view.can_pause, view.can_resume), ("Paused until 14:30", false, true));
        let view = TrayView::new(&Status::Counting { minutes: 12 }, Lang::En);
        assert_eq!(view.tooltip, "Noodle\nNext break in 12 min");
        assert!(view.can_take_break && view.can_pause && !view.can_resume);
        assert!(!TrayView::new(&Status::Break, Lang::En).can_take_break);
    }

    #[test]
    fn arabic_counts_minutes_properly() {
        let words: Vec<_> = [1, 2, 3, 10, 11, 30, 103, 120].map(minutes_ar).into();
        assert_eq!(words, ["دقيقة", "دقيقتين", "3 دقائق", "10 دقائق", "11 دقيقة", "30 دقيقة", "103 دقائق", "120 دقيقة"]);
    }
}
