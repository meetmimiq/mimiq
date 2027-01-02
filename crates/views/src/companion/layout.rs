use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use state::{Clip, ClipsView};

use super::panel::{CARD_HEIGHT, CARD_PITCH, GRID_COLUMNS, LIST_INSET, ROW_HEIGHT, ROW_PITCH};

pub const SECTION_PITCH: f32 = 26.;
const SECTION_GAP: f32 = 8.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Today,
    Yesterday,
    Week,
    Month,
    Older,
}

impl Period {
    const STARTS: [(Self, i64); 4] = [
        (Self::Today, 0),
        (Self::Yesterday, 1),
        (Self::Week, 6),
        (Self::Month, 29),
    ];

    /// Much faster than finding each clip's day, at every frame.
    fn starts(now: i64, tz: &TimeZone) -> [(Self, i64); 4] {
        let today = Timestamp::from_millisecond(now)
            .unwrap_or_default()
            .to_zoned(tz.clone())
            .date();
        Self::STARTS.map(|(period, days)| {
            let start = today
                .saturating_sub(days.days())
                .to_zoned(tz.clone())
                .map_or(i64::MIN, |start| start.timestamp().as_millisecond());
            (period, start)
        })
    }

    fn of(at: i64, starts: &[(Self, i64); 4]) -> Self {
        starts
            .iter()
            .find(|(_, start)| at >= *start)
            .map_or(Self::Older, |(period, _)| *period)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::Yesterday => "Yesterday",
            Self::Week => "Previous 7 days",
            Self::Month => "Previous 30 days",
            Self::Older => "Older",
        }
    }
}

pub struct Section {
    pub period: Period,
    pub top: f32,
    pub first: usize,
}

#[derive(Default)]
pub struct Layout {
    pub view: ClipsView,
    pub rows: Vec<f32>,
    pub columns: Vec<usize>,
    pub sections: Vec<Section>,
    pub unread: usize,
}

impl Layout {
    pub fn new(clips: &[Clip], now: i64, view: ClipsView) -> Self {
        let starts = Period::starts(now, &TimeZone::system());
        Self::of_periods(
            clips.iter().map(|clip| Period::of(clip.copied_at, &starts)),
            view,
        )
    }

    pub fn plain(rows: usize, view: ClipsView) -> Self {
        let mut layout = Self::of_periods((0..rows).map(|_| Period::Today), view);
        layout.rows.iter_mut().for_each(|top| *top -= SECTION_PITCH);
        layout.sections.clear();
        layout
    }

    fn of_periods(periods: impl IntoIterator<Item = Period>, view: ClipsView) -> Self {
        let mut layout = Self {
            view,
            ..Self::default()
        };
        let per_line = layout.per_line();
        let pitch = layout.pitch();
        let mut y = 0.;
        let mut column = 0;
        for (i, period) in periods.into_iter().enumerate() {
            if layout
                .sections
                .last()
                .is_none_or(|last| last.period != period)
            {
                if i > 0 {
                    y += pitch + SECTION_GAP;
                }
                layout.sections.push(Section {
                    period,
                    top: y,
                    first: i,
                });
                y += SECTION_PITCH;
                column = 0;
            } else if column == per_line {
                y += pitch;
                column = 0;
            }
            layout.rows.push(y);
            layout.columns.push(column);
            column += 1;
        }
        layout
    }

    pub fn per_line(&self) -> usize {
        match self.view {
            ClipsView::List => 1,
            ClipsView::Grid => GRID_COLUMNS,
        }
    }

    pub fn pitch(&self) -> f32 {
        match self.view {
            ClipsView::List => ROW_PITCH,
            ClipsView::Grid => CARD_PITCH,
        }
    }

    pub fn item_height(&self) -> f32 {
        match self.view {
            ClipsView::List => ROW_HEIGHT,
            ClipsView::Grid => CARD_HEIGHT,
        }
    }

    pub fn height(&self) -> f32 {
        self.rows.last().map_or(0., |top| {
            let per_line = self.per_line();
            let free = per_line - 1 - self.columns.last().copied().unwrap_or(0);
            let lines = self.unread.saturating_sub(free).div_ceil(per_line);
            top + lines as f32 * self.pitch() + self.item_height() + LIST_INSET
        })
    }

    pub fn spot(&self, i: usize, column_pitch: f32) -> [f32; 2] {
        let column = self.columns.get(i).copied().unwrap_or(0);
        [
            column as f32 * column_pitch,
            self.rows.get(i).copied().unwrap_or(0.),
        ]
    }

    pub fn reach(&self, i: usize) -> f32 {
        let top = self.rows.get(i).copied().unwrap_or(0.);
        self.sections
            .iter()
            .find(|section| self.rows.get(section.first) == Some(&top))
            .map_or(top, |section| section.top)
    }

    pub fn first_from(&self, y: f32) -> usize {
        self.rows
            .partition_point(|top| *top < y)
            .min(self.rows.len().saturating_sub(1))
    }

    pub fn arrow(&self, from: Option<usize>, key: &str) -> Option<usize> {
        let last = self.rows.len().checked_sub(1)?;
        let Some(from) = from else {
            return (key != "up").then_some(0);
        };
        match key {
            "up" => self.next_line(from, false),
            // No wrapping round: the last row loaded is not the oldest clip.
            "down" => Some(self.next_line(from, true).unwrap_or(from)),
            "right" => Some((from + 1).min(last)),
            _ => Some(from.saturating_sub(1)),
        }
    }

    fn next_line(&self, i: usize, down: bool) -> Option<usize> {
        let top = *self.rows.get(i)?;
        let column = self.columns[i];
        let line = if down {
            let start = (i + 1..self.rows.len()).find(|&j| self.rows[j] > top)?;
            let end = (start..self.rows.len())
                .take_while(|&j| self.rows[j] == self.rows[start])
                .last()?;
            start..=end
        } else {
            let end = (0..i).rev().find(|&j| self.rows[j] < top)?;
            let start = (0..=end)
                .rev()
                .take_while(|&j| self.rows[j] == self.rows[end])
                .last()?;
            start..=end
        };
        Some((line.start() + column).min(*line.end()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 60 * 60 * 1000;
    const DAY: i64 = 24 * HOUR;

    #[test]
    fn periods_follow_calendar_days() {
        let now = 500 * DAY + 12 * HOUR;
        let starts = Period::starts(now, &TimeZone::UTC);
        let periods =
            [0, 1, 2, 6, 7, 29, 30, 400].map(|days| Period::of(now - days * DAY, &starts));
        assert_eq!(
            periods,
            [
                Period::Today,
                Period::Yesterday,
                Period::Week,
                Period::Week,
                Period::Month,
                Period::Month,
                Period::Older,
                Period::Older,
            ]
        );
    }

    #[test]
    fn a_header_opens_each_period() {
        let layout = Layout::of_periods(
            [
                Period::Today,
                Period::Today,
                Period::Yesterday,
                Period::Older,
            ],
            ClipsView::List,
        );
        let firsts: Vec<_> = layout
            .sections
            .iter()
            .map(|s| (s.period, s.first))
            .collect();
        assert_eq!(
            firsts,
            [
                (Period::Today, 0),
                (Period::Yesterday, 2),
                (Period::Older, 3)
            ]
        );
        assert_eq!(layout.rows[0], SECTION_PITCH);
        assert_eq!(layout.rows[1], SECTION_PITCH + ROW_PITCH);
        assert_eq!(
            layout.sections[1].top,
            SECTION_PITCH + 2. * ROW_PITCH + SECTION_GAP
        );
        assert_eq!(layout.reach(2), layout.sections[1].top);
        assert_eq!(layout.reach(1), layout.rows[1]);
    }

    #[test]
    fn an_empty_list_has_no_height() {
        assert_eq!(Layout::of_periods([], ClipsView::List).height(), 0.);
    }

    #[test]
    fn unread_rows_take_their_place() {
        for view in [ClipsView::List, ClipsView::Grid] {
            let all = Layout::plain(5, view);
            let some = Layout {
                unread: 3,
                ..Layout::plain(2, view)
            };
            assert_eq!(some.height(), all.height());
        }
    }

    #[test]
    fn a_plain_list_starts_at_the_top() {
        let layout = Layout::plain(3, ClipsView::List);
        assert_eq!(layout.rows, [0., ROW_PITCH, 2. * ROW_PITCH]);
        assert!(layout.sections.is_empty());
    }

    #[test]
    fn cards_fill_lines_and_each_period_starts_one() {
        let layout = Layout::of_periods(
            [
                Period::Today,
                Period::Today,
                Period::Today,
                Period::Today,
                Period::Yesterday,
            ],
            ClipsView::Grid,
        );
        assert_eq!(layout.columns, [0, 1, 2, 0, 0]);
        assert_eq!(layout.rows[2], SECTION_PITCH);
        assert_eq!(layout.rows[3], SECTION_PITCH + CARD_PITCH);
        assert_eq!(
            layout.sections[1].top,
            SECTION_PITCH + 2. * CARD_PITCH + SECTION_GAP
        );
        assert_eq!(layout.reach(1), 0.);
        assert_eq!(layout.reach(3), layout.rows[3]);
    }

    #[test]
    fn the_first_clip_in_view_is_the_one_the_other_view_starts_at() {
        let layout = Layout::plain(7, ClipsView::Grid);
        assert_eq!(layout.first_from(0.), 0);
        assert_eq!(layout.first_from(1.), 3);
        assert_eq!(layout.first_from(CARD_PITCH), 3);
        assert_eq!(layout.first_from(100. * CARD_PITCH), 6);
        assert_eq!(Layout::default().first_from(0.), 0);
    }

    #[test]
    fn up_and_down_keep_to_the_column() {
        let layout = Layout::plain(7, ClipsView::Grid);
        assert_eq!(layout.next_line(1, true), Some(4));
        assert_eq!(layout.next_line(5, true), Some(6));
        assert_eq!(layout.next_line(6, true), None);
        assert_eq!(layout.next_line(4, false), Some(1));
        assert_eq!(layout.next_line(2, false), None);
        let list = Layout::plain(3, ClipsView::List);
        assert_eq!(list.next_line(1, true), Some(2));
        assert_eq!(list.next_line(1, false), Some(0));
    }

    #[test]
    fn arrows_leave_from_the_clip_lit_or_enter_the_list_on_the_first() {
        let layout = Layout::plain(7, ClipsView::Grid);
        assert_eq!(layout.arrow(None, "down"), Some(0));
        assert_eq!(layout.arrow(None, "right"), Some(0));
        assert_eq!(layout.arrow(None, "up"), None);
        assert_eq!(layout.arrow(Some(4), "down"), Some(6));
        assert_eq!(layout.arrow(Some(4), "up"), Some(1));
        assert_eq!(layout.arrow(Some(4), "right"), Some(5));
        assert_eq!(layout.arrow(Some(4), "left"), Some(3));
        assert_eq!(layout.arrow(Some(6), "down"), Some(6));
        assert_eq!(layout.arrow(Some(6), "right"), Some(6));
        assert_eq!(layout.arrow(Some(1), "up"), None);
        assert_eq!(Layout::default().arrow(Some(2), "down"), None);
    }

    #[test]
    fn days_are_local() {
        let tz = TimeZone::fixed(jiff::tz::offset(2));
        let (late, next) = (DAY - HOUR, DAY + HOUR);
        let period = |tz: TimeZone| Period::of(late, &Period::starts(next, &tz));
        assert_eq!(period(TimeZone::UTC), Period::Yesterday);
        assert_eq!(period(tz), Period::Today);
    }
}
