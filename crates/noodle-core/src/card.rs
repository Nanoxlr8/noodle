//! The card window as the engine sees it: which one is open, whether its page is alive, how big it
//! is and where it goes. The host creates and destroys the real window.

use crate::session::State;
use crate::settings::Corner;
use crate::time::SECOND;
use serde::Serialize;

/// Time for the first card to load and draw. Nothing is on screen while it loads, and WebView2 can
/// take several seconds to start on a busy computer.
const OPEN_MS: u64 = 10 * SECOND;
/// Time for the one replacement card.
const REOPEN_MS: u64 = 20 * SECOND;
/// The page reports every second; silence this long means it crashed or hangs.
const SILENT_MS: u64 = 5 * SECOND;

/// Card sizes in logical pixels. The window never changes size within a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

const NUDGE: Size = Size { width: 408, height: 104 };
const EXERCISE: Size = Size { width: 408, height: 216 };

/// Distance to the edges of the work area, in logical pixels.
const MARGIN: f64 = 16.0;

pub fn size_for(state: State) -> Size {
    match state {
        State::Nudge => NUDGE,
        State::Running | State::Paused(_) | State::Done => EXERCISE,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Loading { until: u64 },
    Alive { heard: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Fine,
    /// The page did not draw in time, crashed or hangs.
    Lost,
}

/// The open card. Each window has its own token, so a late message from an old window is ignored.
#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub token: u64,
    /// The size the window has, or will have when it appears.
    pub size: Size,
    page: Page,
    replaced: bool,
}

impl Card {
    pub fn open(token: u64, size: Size, at: u64) -> Card {
        Card { token, size, page: Page::Loading { until: at + OPEN_MS }, replaced: false }
    }

    /// The card that takes over from this one, or `None` if this one was already a replacement.
    pub fn replacement(&self, token: u64, at: u64) -> Option<Card> {
        (!self.replaced).then_some(Card { token, size: self.size, page: Page::Loading { until: at + REOPEN_MS }, replaced: true })
    }

    /// The page has drawn its first frame. Returns true the first time.
    pub fn painted(&mut self, at: u64) -> bool {
        let first = matches!(self.page, Page::Loading { .. });
        self.page = Page::Alive { heard: at };
        first
    }

    pub fn heard(&mut self, at: u64) {
        if let Page::Alive { heard } = &mut self.page {
            *heard = at;
        }
    }

    /// Restarts the patience, after the computer slept or was locked.
    pub fn forgive(&mut self, at: u64) {
        match &mut self.page {
            Page::Loading { until } => *until = (*until).max(at + OPEN_MS),
            Page::Alive { heard } => *heard = at,
        }
    }

    pub fn is_visible(&self) -> bool {
        matches!(self.page, Page::Alive { .. })
    }

    pub fn health(&self, at: u64) -> Health {
        let lost = match self.page {
            Page::Loading { until } => at >= until,
            Page::Alive { heard } => at.saturating_sub(heard) >= SILENT_MS,
        };
        if lost {
            Health::Lost
        } else {
            Health::Fine
        }
    }
}

/// A rectangle in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Where the card goes on a screen with this work area and scale factor.
pub fn place(work: Rect, scale: f64, size: Size, corner: Corner) -> Rect {
    let px = |logical: f64| (logical * scale).round() as i32;
    let margin = px(MARGIN);
    let width = px(size.width.into()).min(work.width - 2 * margin);
    let height = px(size.height.into()).min(work.height - 2 * margin);
    let (left, top) = (work.x + margin, work.y + margin);
    let (right, bottom) = (work.x + work.width - margin - width, work.y + work.height - margin - height);
    let (x, y) = match corner {
        Corner::BottomRight => (right, bottom),
        Corner::BottomLeft => (left, bottom),
        Corner::TopRight => (right, top),
        Corner::TopLeft => (left, top),
    };
    Rect { x, y, width, height }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_that_never_draws_is_replaced_once() {
        let mut card = Card::open(1, NUDGE, 0);
        card.heard(9_000);
        assert_eq!(card.health(OPEN_MS - 1), Health::Fine);
        assert_eq!(card.health(OPEN_MS), Health::Lost);
        let second = card.replacement(2, OPEN_MS).unwrap();
        assert_eq!(second.health(OPEN_MS + REOPEN_MS), Health::Lost);
        assert!(second.replacement(3, 0).is_none());
    }

    #[test]
    fn a_silent_page_is_lost() {
        let mut card = Card::open(1, NUDGE, 0);
        assert!(card.painted(800));
        assert!(!card.painted(900));
        card.heard(4_000);
        assert_eq!(card.health(4_000 + SILENT_MS - 1), Health::Fine);
        assert_eq!(card.health(4_000 + SILENT_MS), Health::Lost);
        card.forgive(60_000);
        assert_eq!(card.health(60_000), Health::Fine);
    }

    #[test]
    fn the_card_stays_inside_the_work_area_at_every_scale() {
        // The second screen sits left of the first and has its taskbar at the top.
        for work in [Rect { x: 0, y: 0, width: 1920, height: 1032 }, Rect { x: -2560, y: 60, width: 2560, height: 1380 }] {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                for corner in [Corner::BottomRight, Corner::BottomLeft, Corner::TopRight, Corner::TopLeft] {
                    for size in [NUDGE, EXERCISE] {
                        let card = place(work, scale, size, corner);
                        assert!(card.x > work.x && card.y > work.y, "{card:?}");
                        assert!(card.x + card.width < work.x + work.width, "{card:?}");
                        assert!(card.y + card.height < work.y + work.height, "{card:?}");
                        assert_eq!(card.width, (408.0 * scale).round() as i32);
                    }
                }
            }
        }
        let card = place(Rect { x: 0, y: 0, width: 1920, height: 1032 }, 1.0, EXERCISE, Corner::BottomRight);
        assert_eq!((card.x + card.width, card.y + card.height), (1904, 1016));
    }
}
