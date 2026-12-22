//! What the search found in a clip: the part of it its row and its card show in place of its
//! start, and where the words typed are in it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    Bounds, Div, HighlightStyle, ParentElement, Pixels, Point, SharedString, Styled, StyledText,
    TextLayout, canvas, div, fill, point, px, size,
};
use state::{Clip, ClipId, Kind, Words};

use super::panel;

/// The first word found shows after this many characters, in a row or in a card's text. Further
/// in, the start is left out, but for half as many.
const BEFORE: usize = 28;
/// The same in a card's caption, a single short line.
const BEFORE_IN_CAPTION: usize = 6;
/// More than a row or a card has room for.
const SHOWN_CHARS: usize = 400;
/// What a list's items may start with.
const BULLETS: [&str; 3] = ["- ", "* ", "• "];
/// A mark behind a word: shorter than its line, and a bit wider than the word.
const MARK_INSET: f32 = 2.;
const MARK_OUTSET: f32 = 1.;
const MARK_RADIUS: f32 = 3.;

/// A text and where the words typed are in it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Marked {
    pub text: SharedString,
    found: Vec<Range<usize>>,
}

impl Marked {
    pub fn new(words: &Words, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            found: words.find(&text),
            text,
        }
    }

    pub fn is_found(&self) -> bool {
        !self.found.is_empty()
    }

    /// The text, its words found lit up on a mark of their own.
    pub fn render(&self, colors: &ui::Colors) -> Div {
        let lit = HighlightStyle {
            color: Some(colors.text),
            ..Default::default()
        };
        let text = StyledText::new(self.text.clone())
            .with_highlights(self.found.iter().map(|range| (range.clone(), lit)));
        let (layout, marked, color) = (text.layout().clone(), self.clone(), colors.found);
        div()
            .relative()
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, (), window, _| {
                        for mark in marked.marks(&layout) {
                            window.paint_quad(fill(mark, color).corner_radii(px(MARK_RADIUS)));
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(text)
    }

    /// Behind each word found, one for each line it wraps on, in the text as laid out.
    fn marks(&self, layout: &TextLayout) -> Vec<Bounds<Pixels>> {
        let height = layout.line_height() - px(2. * MARK_INSET);
        let mut marks: Vec<Bounds<Pixels>> = Vec::new();
        for range in &self.found {
            let Some(mut from) = layout.position_for_index(range.start) else {
                break;
            };
            let mut to = from;
            let mut add = |from: Point<Pixels>, to: Point<Pixels>| {
                if to.x > from.x {
                    // The text is clipped where its lines start.
                    let left = (from.x - px(MARK_OUTSET)).max(layout.bounds().left());
                    marks.push(Bounds::new(
                        point(left, from.y + px(MARK_INSET)),
                        size(to.x + px(MARK_OUTSET) - left, height),
                    ));
                }
            };
            for (at, c) in self.text[range.clone()].char_indices() {
                // Past the end of a text cut short.
                let Some(next) = layout.position_for_index(range.start + at + c.len_utf8()) else {
                    break;
                };
                if next.y > to.y {
                    add(from, to);
                    from = point(layout.bounds().left(), next.y);
                }
                to = next;
            }
            add(from, to);
        }
        marks
    }
}

pub struct Excerpt {
    pub line: Marked,
    /// A text's or some code's on its card, from the line found on.
    pub text: Marked,
    /// The others' on their card, where a link's page is told apart from its site.
    pub caption: Marked,
    pub site: Option<Marked>,
    pub app: Option<Marked>,
    /// The site it was copied from, when a word is nowhere else.
    pub source_site: Option<Marked>,
    /// All the text read in its image, when a word is in it.
    pub read_text: Option<Marked>,
}

impl Excerpt {
    fn new(query: &str, clip: &Clip) -> Self {
        let words = Words::new(query);
        let name = panel::name(clip);
        let read = clip.read_text.as_deref().unwrap_or_default();
        let searched = match clip.kind {
            Kind::Image => read,
            Kind::Files => &format!("{}\n{read}", clip.content),
            _ => &clip.content,
        };
        let best = best_line(&words, searched);
        let is_text = matches!(clip.kind, Kind::Text | Kind::Code);
        // A link's name is all of it, but for its scheme.
        let named = clip.kind == Kind::Link
            || best
                .as_ref()
                .is_none_or(|best| words.count(&name) >= best.count);
        let (shown, cut) = match &best {
            Some(best) if !named => (best.text.trim(), is_text),
            _ => (name.as_str(), false),
        };

        let text = best.as_ref().filter(|_| is_text).map(|best| {
            let first = from_the_first_found(&words, best.text, BEFORE, cut);
            let rest = panel::card_text(&searched[best.at + best.text.len()..]);
            format!("{first}\n{rest}").trim_end().to_owned()
        });
        let link = shown.split_once('/').filter(|_| clip.kind == Kind::Link);
        let caption = link.map_or(shown, |(_, page)| page);
        let caption = from_the_first_found(&words, caption, BEFORE_IN_CAPTION, false);
        Self {
            line: Marked::new(&words, from_the_first_found(&words, shown, BEFORE, cut)),
            text: Marked::new(&words, text.unwrap_or_default()),
            // Its picture tells it is an image.
            caption: if clip.kind == Kind::Image && named {
                Marked {
                    text: caption.into(),
                    found: Vec::new(),
                }
            } else {
                Marked::new(&words, caption)
            },
            site: link.map(|(site, _)| Marked::new(&words, site.to_owned())),
            read_text: Some(Marked::new(&words, read.to_owned())).filter(Marked::is_found),
            app: clip
                .source_app
                .as_ref()
                .map(|app| Marked::new(&words, app.clone())),
            source_site: clip.source_site().and_then(|site| {
                let app = clip.source_app.as_deref().unwrap_or_default();
                let site = Marked::new(&words.missing(&[&name, searched, app]), site);
                site.is_found().then_some(site)
            }),
        }
    }
}

struct Line<'a> {
    at: usize,
    text: &'a str,
    count: usize,
}

/// The line of `text` holding the most words, the first one if several do.
fn best_line<'a>(words: &Words, text: &'a str) -> Option<Line<'a>> {
    let mut at = 0;
    let mut best: Option<Line> = None;
    for whole in text.split_inclusive('\n') {
        let line = Line {
            at,
            text: whole.trim_end(),
            count: words.count(whole),
        };
        at += whole.len();
        if !line.text.is_empty() && best.as_ref().is_none_or(|best| line.count > best.count) {
            best = Some(line);
        }
    }
    best
}

/// `line` from its start, or from shortly before the first word found when it is more than
/// `before` characters in. It opens with "…" when something is left out, or `cut` before it.
fn from_the_first_found(words: &Words, line: &str, before: usize, cut: bool) -> String {
    let found = words.find(line).first().map_or(0, |range| range.start);
    let start = if line[..found].chars().count() <= before {
        0
    } else {
        let start = line[..found]
            .char_indices()
            .rev()
            .nth(before / 2 - 1)
            .map_or(0, |(at, _)| at);
        // Rather at a word's start, or a folder's.
        let between = |c: char| c.is_whitespace() || matches!(c, '/' | '\\');
        if line[..start].ends_with(between) {
            start
        } else {
            line[start..found]
                .find(between)
                .map_or(start, |space| start + space)
        }
    };
    let shown: String = line[start..].chars().take(SHOWN_CHARS).collect();
    if start > 0 || cut {
        let shown = shown.trim_start();
        let item = BULLETS.iter().find_map(|bullet| shown.strip_prefix(bullet));
        format!("…{}", item.unwrap_or(shown))
    } else {
        shown
    }
}

/// The clips' excerpts for the search under way, made as they come into view: they are drawn
/// again at every frame.
#[derive(Default)]
pub struct Excerpts(RefCell<Cache>);

#[derive(Default)]
struct Cache {
    query: String,
    /// By when the clip was copied too, as a new one may take a deleted one's place, and by the
    /// length of the text read in its images, which comes later.
    excerpts: HashMap<(ClipId, i64, Option<usize>), Rc<Excerpt>>,
}

impl Excerpts {
    /// `None` when nothing is searched.
    pub fn of(&self, query: &str, clip: &Clip) -> Option<Rc<Excerpt>> {
        if query.trim().is_empty() {
            return None;
        }
        let mut cache = self.0.borrow_mut();
        if cache.query != query {
            *cache = Cache {
                query: query.to_owned(),
                ..Default::default()
            };
        }
        let read = clip.read_text.as_ref().map(String::len);
        let excerpt = cache
            .excerpts
            .entry((clip.id, clip.copied_at, read))
            .or_insert_with(|| Rc::new(Excerpt::new(query, clip)));
        Some(excerpt.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(query: &str, line: &str, before: usize) -> String {
        from_the_first_found(&Words::new(query), line, before, false)
    }

    #[test]
    fn a_line_starts_shortly_before_a_word_far_in_it() {
        let line = "Prochain point avec Camille sur la facture du logo";
        assert_eq!(shown("camille", line, 28), line);
        assert_eq!(shown("facture", line, 28), "…sur la facture du logo");
        assert_eq!(shown("facture", line, 6), "…la facture du logo");
        assert_eq!(shown("absent", line, 6), line);
        let path = "C:\\Windows\\Fonts";
        assert_eq!(shown("fonts", path, 6), "…\\Fonts");
        // Without a space to start at.
        assert_eq!(shown("été", "aaaaaaaaaaété", 6), "…aaaété");
    }

    #[test]
    fn a_line_cut_before_opens_with_an_ellipsis() {
        let words = Words::new("budget");
        let line = from_the_first_found(&words, "- Budget validé", 28, true);
        assert_eq!(line, "…Budget validé");
        let line = from_the_first_found(&words, "  --budget 5", 28, true);
        assert_eq!(line, "…--budget 5");
    }

    #[test]
    fn the_line_with_the_most_words_is_chosen() {
        let text = "\nLogo\nRelire\n  la facture du logo\nfacture, logo\n";
        let best = |query| best_line(&Words::new(query), text).unwrap();
        assert_eq!(best("facture logo").text, "  la facture du logo");
        assert_eq!(best("logo").text, "Logo");
        assert_eq!(best("absent").text, "Logo");
        let line = best("facture");
        assert!(text[line.at..].starts_with(line.text));
        assert!(best_line(&Words::new("a"), " \n").is_none());
    }
}
