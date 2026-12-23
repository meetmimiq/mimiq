//! A clip's row, or its card, unfolding into its details, and folding back. The box's edges, the
//! preview and each thing on the page have a spring of their own: they follow one another instead
//! of moving as one. The rest of the list parts to make room.

use gpui::SpringConfig;
use ui::Spring;

use super::{lerp, motion};

// The preview leads, the box follows, its bottom last.
const WIDTH: SpringConfig = motion::spring(420., 33.);
const RISE: SpringConfig = motion::spring(330., 31.);
const TOP: SpringConfig = motion::spring(360., 35.);
const BOTTOM: SpringConfig = motion::spring(300., 33.);
/// Folding back, they all go together, without a bounce.
const FOLD: SpringConfig = motion::spring(430., 41.);
// What is on the page comes in one after another, and leaves at once, ahead of the box.
const ITEM: SpringConfig = motion::spring(420., 29.);
const ITEM_GONE: SpringConfig = motion::spring(1100., 66.);
/// In seconds from the start, then from one to the next.
const ITEMS_AFTER: f32 = 0.07;
const ITEMS_APART: f32 = 0.026;
/// Those further down come in with the last one.
const ITEMS: usize = 16;
/// The preview's text shows from this wide on, whole a little further.
const WORDS_FROM: f32 = 0.9;
const WORDS_OVER: f32 = 0.09;
/// The list stays as it is until the row has unfolded this far.
const LIST_FADES_FROM: f32 = 0.26;
/// Folded back, to less than half a pixel.
const FOLDED: f32 = 0.001;
/// Two places in the list closer than this are the same.
const SAME_PLACE: f32 = 1.;

/// From 0 (the clip list) to 1 (a clip's details).
pub struct Unfold {
    width: Spring,
    rise: Spring,
    top: Spring,
    bottom: Spring,
    items: [Spring; ITEMS],
    /// Seconds since it opened, while it does.
    opened_for: Option<f32>,
    turned: Spring,
}

impl Unfold {
    pub fn new() -> Self {
        Self {
            width: Spring::new(0., WIDTH),
            rise: Spring::new(0., RISE),
            top: Spring::new(0., TOP),
            bottom: Spring::new(0., BOTTOM),
            items: [Spring::new(0., ITEM); ITEMS],
            opened_for: None,
            turned: Spring::new(0., motion::SLIDE),
        }
    }

    pub fn open(&mut self) {
        self.width.to_with(1., WIDTH);
        self.rise.to_with(1., RISE);
        self.top.to_with(1., TOP);
        self.bottom.to_with(1., BOTTOM);
        self.turned.to(1.);
        self.opened_for = Some(0.);
    }

    pub fn close(&mut self) {
        for edge in self.edges() {
            edge.to_with(0., FOLD);
        }
        for item in &mut self.items {
            item.to_with(0., ITEM_GONE);
        }
        self.turned.to(0.);
        self.opened_for = None;
    }

    /// Folded back at once. The eyes still take their time.
    pub fn fold(&mut self) {
        for edge in self.edges() {
            edge.jump(0.);
        }
        for item in &mut self.items {
            item.jump(0.);
        }
        self.opened_for = None;
    }

    pub fn reset(&mut self) {
        self.fold();
        self.turned.jump(0.);
    }

    pub fn step(&mut self, dt: f32) {
        if let Some(age) = &mut self.opened_for {
            *age += dt;
            for (i, item) in self.items.iter_mut().enumerate() {
                if item.target() < 1. && *age >= ITEMS_AFTER + i as f32 * ITEMS_APART {
                    item.to_with(1., ITEM);
                }
            }
        }
        for edge in self.edges() {
            edge.step(dt);
        }
        for item in &mut self.items {
            item.step(dt);
        }
        self.turned.step(dt);
    }

    fn edges(&mut self) -> [&mut Spring; 4] {
        [
            &mut self.width,
            &mut self.rise,
            &mut self.top,
            &mut self.bottom,
        ]
    }

    pub fn is_folded(&self) -> bool {
        [&self.width, &self.rise, &self.top, &self.bottom]
            .iter()
            .all(|edge| edge.value() < FOLDED)
    }

    /// The preview is in its place, for good.
    pub fn is_settled(&self) -> bool {
        [&self.width, &self.rise]
            .iter()
            .all(|side| side.target() == 1. && side.is_at_rest())
    }

    /// How far the companion has turned to the details.
    pub fn turned(&self) -> f32 {
        self.turned.value().clamp(0., 1.)
    }

    /// How tall the box is, from the row's height to the panel's.
    pub fn unfolded(&self) -> f32 {
        ((self.top.value() + self.bottom.value()) / 2.).clamp(0., 1.)
    }

    /// How wide the preview and the box are, from the tile's and the row's.
    pub fn widened(&self) -> f32 {
        self.width.value().clamp(0., 1.)
    }

    /// How large the preview is, from the tile. It goes a hair past its size.
    pub fn grown(&self) -> f32 {
        (self.width.value() + self.rise.value()) / 2.
    }

    pub fn list_opacity(&self) -> f32 {
        (1. - (self.unfolded() - LIST_FADES_FROM) / (1. - LIST_FADES_FROM)).clamp(0., 1.)
    }

    /// How far each thing on the page has come in, from its top to its bottom.
    pub fn items(&self) -> impl Iterator<Item = f32> {
        let last = self.items[ITEMS - 1].value();
        self.items
            .iter()
            .map(Spring::value)
            .chain(std::iter::repeat(last))
    }

    /// How far the preview's text shows. It is laid out at its full width: it waits for the
    /// preview to be about as wide, rather than show cut.
    pub fn words(&self) -> f32 {
        let wide = (self.width.value() - WORDS_FROM) / WORDS_OVER;
        self.items[0].value().clamp(0., 1.) * wide.clamp(0., 1.)
    }

    /// The box, as `[left, top, width, height]`, growing out of the `row`'s bounds to all of
    /// `size`.
    pub fn bounds(
        &self,
        [left, top, width, height]: [f32; 4],
        [full_width, full_height]: [f32; 2],
    ) -> [f32; 4] {
        let widened = self.widened();
        let box_left = lerp(left, 0., widened);
        let box_right = lerp(left + width, full_width, widened);
        let box_top = lerp(top, 0., self.top.value().clamp(0., 1.));
        let box_bottom = lerp(top + height, full_height, self.bottom.value().clamp(0., 1.));
        [
            box_left,
            box_top,
            box_right - box_left,
            box_bottom - box_top,
        ]
    }

    /// The preview, as `[left, top, width, height]`, growing out of the `tile`'s bounds to its
    /// `place`.
    pub fn preview(&self, tile: [f32; 4], place: [f32; 4]) -> [f32; 4] {
        let (across, up) = (self.width.value(), self.rise.value());
        [
            lerp(tile[0], place[0], across),
            lerp(tile[1], place[1], up),
            lerp(tile[2], place[2], across),
            lerp(tile[3], place[3], self.grown()),
        ]
    }

    /// The list parting around the row `at` this place in it, `[left, top]`, whose bounds the
    /// box grows from.
    pub fn parting(&self, at: [f32; 2], row: [f32; 4], size: [f32; 2]) -> Parting {
        let [left, top, width, height] = self.bounds(row, size);
        Parting {
            at,
            left: row[0] - left,
            right: left + width - (row[0] + row[2]),
            up: row[1] - top,
            down: top + height - (row[1] + row[3]),
        }
    }
}

/// How far the unfolding row pushes what is on each of its sides.
#[derive(Clone, Copy, Default, Debug)]
pub struct Parting {
    at: [f32; 2],
    left: f32,
    right: f32,
    pub up: f32,
    pub down: f32,
}

impl Parting {
    /// How far what is at `[left, top]` in the list is pushed, `[x, y]`: what is above goes up,
    /// what is below goes down, and the cards on the same line go aside.
    pub fn push(&self, [left, top]: [f32; 2]) -> [f32; 2] {
        let [at_left, at_top] = self.at;
        if top < at_top - SAME_PLACE {
            [0., -self.up]
        } else if top > at_top + SAME_PLACE {
            [0., self.down]
        } else if left < at_left - SAME_PLACE {
            [-self.left, 0.]
        } else if left > at_left + SAME_PLACE {
            [self.right, 0.]
        } else {
            [0., 0.]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f32; 2] = [358., 478.];
    const FRAME: f32 = 1. / 120.;

    fn row(top: f32) -> [f32; 4] {
        [6., top, 346., 46.]
    }

    fn run(page: &mut Unfold, seconds: f32) {
        for _ in 0..(seconds / FRAME).round() as usize {
            page.step(FRAME);
        }
    }

    fn close_to(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.5)
    }

    #[test]
    fn fills_the_panel_then_folds_back_into_the_row() {
        let mut page = Unfold::new();
        assert!(page.is_folded() && !page.is_settled());
        assert_eq!(page.bounds(row(234.), SIZE), row(234.));
        page.open();
        run(&mut page, 1.5);
        assert!(page.is_settled());
        assert_eq!(page.bounds(row(234.), SIZE), [0., 0., 358., 478.]);
        assert_eq!(page.list_opacity(), 0.);
        assert_eq!((page.words(), page.turned()), (1., 1.));
        assert!(page.items().take(ITEMS + 4).all(|item| item == 1.));
        page.close();
        assert!(!page.is_settled());
        run(&mut page, 0.6);
        assert!(page.is_folded());
        assert!(close_to(page.bounds(row(234.), SIZE), row(234.)));
        assert_eq!(page.list_opacity(), 1.);
    }

    #[test]
    fn things_come_in_one_after_another() {
        let mut page = Unfold::new();
        page.open();
        run(&mut page, 0.16);
        let items: Vec<f32> = page.items().take(5).collect();
        assert!(items.windows(2).all(|pair| pair[0] >= pair[1]));
        assert!(items[0] > 0.3 && items[4] == 0.);
        // Closed before they all came, none comes in any more.
        page.close();
        run(&mut page, 0.3);
        assert!(page.items().take(ITEMS).all(|item| item < 0.02));
    }

    #[test]
    fn the_preview_stays_in_the_box() {
        for top in [84., 134., 234., 392.] {
            for height in [42., 122., 220.] {
                let mut page = Unfold::new();
                let mut check = |seconds: f32, open: bool| {
                    if open {
                        page.open();
                    } else {
                        page.close();
                    }
                    for _ in 0..(seconds / FRAME) as usize {
                        page.step(FRAME);
                        let [_, box_top, _, box_height] = page.bounds(row(top), SIZE);
                        let [_, y, _, h] =
                            page.preview([14., top + 8., 30., 30.], [10., 44., 338., height]);
                        assert!(y >= box_top - 1., "{top} {height}: {y} over {box_top}");
                        assert!(y + h <= box_top + box_height + 1., "{top} {height}");
                    }
                };
                // Turned back half-way, then again.
                check(0.12, true);
                check(0.08, false);
                check(1., true);
                check(0.6, false);
            }
        }
    }

    #[test]
    fn the_list_parts_around_the_row() {
        let mut page = Unfold::new();
        let at = [115., 108.];
        let card = [121., 192., 111., 104.];
        assert_eq!(
            page.parting(at, card, SIZE).push([0., 0.]).map(f32::abs),
            [0., 0.]
        );
        page.open();
        run(&mut page, 1.5);
        let parting = page.parting(at, card, SIZE);
        assert_eq!(parting.push([230., 0.]), [0., -192.]);
        assert_eq!(parting.push([0., 216.]), [0., 478. - 296.]);
        assert_eq!(parting.push([0., 108.]), [-121., 0.]);
        assert_eq!(parting.push([230., 108.]), [358. - 232., 0.]);
        assert_eq!(parting.push(at), [0., 0.]);
        assert_eq!(Parting::default().push([0., 50.]), [0., 0.]);
    }
}
