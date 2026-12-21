//! Arranging the collections' tabs: one dragged slides along the others under the cursor,
//! they part where it would go, and it settles there once dropped. The favorites' and the
//! history's tabs stay first.

use std::cell::{Cell, RefCell};

use gpui::{App, Context};
use sound::{Sound, play};
use state::CollectionId;

use super::{Companion, motion};

/// How close to the ends of the row the dragged tab scrolls it, and how fast at the very end.
const SCROLL_EDGE: f32 = 32.;
const SCROLL_SPEED: f32 = 480.;
/// How close to its place, in pixels, a dropped tab has landed and goes back among the others.
const LANDED: f32 = 0.5;

/// Where the tabs are laid out in the window, noted as they are drawn.
#[derive(Default)]
pub struct TabSlots {
    /// The left and right ends of the row they scroll in.
    pub row: Cell<[f32; 2]>,
    /// Each tab after the favorites' and the history's: its left end and its width, where it
    /// is laid out, whether it was moved aside or not.
    pub tabs: RefCell<Vec<[f32; 2]>>,
}

impl TabSlots {
    pub fn note(&self, i: usize, [left, width]: [f32; 2]) {
        let mut tabs = self.tabs.borrow_mut();
        if tabs.len() <= i {
            tabs.resize(i + 1, [0., 0.]);
        }
        tabs[i] = [left, width];
    }
}

/// A collection's tab dragged along the others.
#[derive(Clone, Copy, Debug)]
pub struct TabSorting {
    pub collection: CollectionId,
    pub from: usize,
    /// Where it goes if dropped now.
    pub to: usize,
    /// Where it was grabbed, from its left end.
    grab: f32,
    /// Its left end, under the cursor.
    left: f32,
}

impl TabSorting {
    /// Where the tab goes with its middle at `x`: past the middle of another, it takes its place.
    fn target(from: usize, x: f32, tabs: &[[f32; 2]]) -> usize {
        let middle = |i: usize| tabs[i][0] + tabs[i][1] / 2.;
        let after = (from + 1..tabs.len()).take_while(|&i| x > middle(i)).last();
        let before = (0..from).rev().take_while(|&i| x < middle(i)).last();
        after.or(before).unwrap_or(from)
    }

    /// The left end of the tab moved from `from` to `to`, once the others have made room.
    fn landing(from: usize, to: usize, tabs: &[[f32; 2]]) -> f32 {
        let end = |i: usize| tabs[i][0] + tabs[i][1];
        if to > from {
            end(to) - tabs[from][1]
        } else {
            tabs[to][0]
        }
    }

    /// How far tab `i` moves: the dragged one with the cursor, the others to make room.
    fn shift(sorting: Option<Self>, i: usize, tabs: &[[f32; 2]]) -> f32 {
        let Some(Self { from, to, left, .. }) = sorting else {
            return 0.;
        };
        if from >= tabs.len() || to >= tabs.len() {
            return 0.;
        }
        let end = |i: usize| tabs[i][0] + tabs[i][1];
        let gap = if from + 1 < tabs.len() {
            tabs[from + 1][0] - end(from)
        } else if from > 0 {
            tabs[from][0] - end(from - 1)
        } else {
            0.
        };
        let room = tabs[from][1] + gap;
        if i == from {
            left - tabs[from][0]
        } else if from < i && i <= to {
            -room
        } else if to <= i && i < from {
            room
        } else {
            0.
        }
    }
}

impl Companion {
    /// Follows a collection's tab dragged along the others, grabbed `grab` pixels from its left
    /// end.
    pub(super) fn sort_tab(&mut self, collection: CollectionId, grab: f32, cx: &App) {
        if self.tab_sorting.is_some() {
            return;
        }
        let from = self
            .clips
            .read(cx)
            .collections()
            .iter()
            .filter(|shown| shown.id != CollectionId::FAVORITES)
            .position(|shown| shown.id == collection);
        let tabs = self.tab_slots.tabs.borrow();
        self.tab_sorting = from.map(|from| TabSorting {
            collection,
            from,
            to: from,
            grab,
            left: tabs.get(from).map_or(0., |[left, _]| *left),
        });
        drop(tabs);
        self.close_menu();
        play(Sound::Peel);
    }

    /// Slides the dragged tab with the cursor and parts the others where it would go, scrolls
    /// them when it is held near an end of the row, and settles it there once dropped.
    pub(super) fn arrange_tabs(&mut self, dt: f32, cx: &mut Context<Self>) {
        if !cx.has_active_drag()
            && let Some(sorting) = self.tab_sorting.take()
        {
            // It glides into its place from where it was let go, still over the others.
            self.tab_landing = Some(sorting.to);
            if sorting.to != sorting.from {
                let landing = {
                    let tabs = self.tab_slots.tabs.borrow();
                    (sorting.from.max(sorting.to) < tabs.len())
                        .then(|| TabSorting::landing(sorting.from, sorting.to, &tabs))
                };
                self.clips.update(cx, |clips, cx| {
                    clips.move_collection(sorting.collection, sorting.to, cx)
                });
                // The new order puts each tab where it had moved to, the dropped one but.
                for spring in &mut self.rig.tab_sort {
                    spring.jump(0.);
                }
                if let (Some(landing), Some(spring)) =
                    (landing, self.rig.tab_sort.get_mut(sorting.to))
                {
                    spring.jump(sorting.left - landing);
                }
                play(Sound::Sort);
            }
        }
        if let Some(landing) = self.tab_landing
            && self
                .rig
                .tab_sort
                .get(landing)
                .is_none_or(|spring| spring.value().abs() < LANDED)
        {
            self.tab_landing = None;
        }
        let count = self.clips.read(cx).collections().len().saturating_sub(1);
        self.tab_slots.tabs.borrow_mut().truncate(count);
        if let (Some(sorting), Some(cursor)) = (&mut self.tab_sorting, self.cursor) {
            let x = f32::from(cursor.x);
            let [start, end] = self.tab_slots.row.get();
            let tabs = self.tab_slots.tabs.borrow();
            if let Some([_, width]) = tabs.get(sorting.from) {
                // It stays in the row, however far the cursor goes.
                sorting.left = (x - sorting.grab).min(end - width).max(start);
                let middle = sorting.left + width / 2.;
                sorting.to = TabSorting::target(sorting.from, middle, &tabs);
            }
            drop(tabs);
            // From 0, an edge's length short of an end, to 1 at it and past it.
            let near = |past_end: f32| (past_end / SCROLL_EDGE + 1.).clamp(0., 1.);
            let push = near(x - end) - near(start - x);
            if push != 0. {
                self.scroll_tabs_by(push * SCROLL_SPEED * dt);
            }
        }
        let tabs = self.tab_slots.tabs.borrow();
        self.rig
            .tab_sort
            .resize_with(count, || ui::Spring::new(0., motion::SLIDE));
        let held = self.tab_sorting.map(|sorting| sorting.from);
        for (i, spring) in self.rig.tab_sort.iter_mut().enumerate() {
            let shift = TabSorting::shift(self.tab_sorting, i, &tabs);
            if held == Some(i) {
                spring.jump(shift);
            } else {
                spring.to(shift);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three tabs 6 apart: 40, 20 and 30 wide.
    const TABS: [[f32; 2]; 3] = [[0., 40.], [46., 20.], [72., 30.]];

    fn sorting(from: usize, to: usize, left: f32) -> Option<TabSorting> {
        Some(TabSorting {
            collection: CollectionId::FAVORITES,
            from,
            to,
            grab: 0.,
            left,
        })
    }

    #[test]
    fn a_tab_takes_the_place_of_those_whose_middle_it_passes() {
        assert_eq!(TabSorting::target(0, 50., &TABS), 0);
        assert_eq!(TabSorting::target(0, 60., &TABS), 1);
        assert_eq!(TabSorting::target(0, 200., &TABS), 2);
        assert_eq!(TabSorting::target(2, 50., &TABS), 1);
        assert_eq!(TabSorting::target(2, -10., &TABS), 0);
        assert_eq!(TabSorting::target(1, 56., &TABS), 1);
    }

    #[test]
    fn the_tabs_part_to_make_room_for_the_dragged_one() {
        let shifts = |from, to, left| {
            [0, 1, 2].map(|i| TabSorting::shift(sorting(from, to, left), i, &TABS))
        };
        assert_eq!(shifts(0, 0, 0.), [0., 0., 0.]);
        // The first, held 70 in, goes last: the others take its 40 and the gap after it.
        assert_eq!(shifts(0, 2, 70.), [70., -46., -46.]);
        // The last goes first: the others make room for its 30 and a gap.
        assert_eq!(shifts(2, 0, 2.), [36., 36., -70.]);
        assert_eq!(TabSorting::shift(None, 1, &TABS), 0.);
    }

    #[test]
    fn a_dropped_tab_lands_where_the_others_made_room() {
        assert_eq!(TabSorting::landing(0, 2, &TABS), 62.);
        assert_eq!(TabSorting::landing(2, 0, &TABS), 0.);
        assert_eq!(TabSorting::landing(0, 1, &TABS), 26.);
    }
}
