//! A clip's text as it looked where it was copied: its bold, its colors, its headings, its lists.
//!
//! The text stays the clip's own: the HTML its app wrote with it only says how each part of it
//! looks. Both are followed side by side, but for their spaces. Where they differ, as when an app
//! writes the bullets of its lists in the text, one catches up with the other.

use std::ops::Range;

use gpui::SharedString;
use storage::Color;

use crate::favicon::attribute;
use crate::link_page::decode;

/// How far one looks for where it meets the other again.
const CATCH_UP: usize = 80;
/// They meet again where this many characters are the same, or all of those left.
const SURE: usize = 4;
/// Two texts that differ this often are not the same one.
const CATCH_UPS: usize = 200;
/// Past this many titles and items, they are drawn as the rest of the text.
const MOST_BLOCKS: usize = 300;
/// Tags with nothing in them to close.
const VOID: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];
/// Tags whose content is no text.
const UNSEEN: [&str; 3] = ["script", "style", "title"];
/// The colors Word goes by their name.
const NAMED: [(&str, &str); 10] = [
    ("aqua", "#00ffff"),
    ("blue", "#0000ff"),
    ("fuchsia", "#ff00ff"),
    ("green", "#008000"),
    ("lime", "#00ff00"),
    ("orange", "#ffa500"),
    ("purple", "#800080"),
    ("red", "#ff0000"),
    ("teal", "#008080"),
    ("yellow", "#ffff00"),
];

#[derive(Clone, PartialEq, Debug)]
pub struct RichText {
    pub blocks: Vec<Block>,
}

/// Lines drawn together.
#[derive(Clone, PartialEq, Debug)]
pub struct Block {
    pub kind: BlockKind,
    pub text: SharedString,
    /// The parts of the text that look like something, in their order.
    pub looks: Vec<(Range<usize>, Look)>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BlockKind {
    Text,
    /// A title, from 1, the largest, to 6.
    Heading(u8),
    /// A list's item, in this many lists.
    Item {
        depth: u8,
        marker: SharedString,
    },
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub underlined: bool,
    pub struck: bool,
    /// Monospaced.
    pub code: bool,
    /// As it reads on a dark background. `None` for the greys, a page's own text.
    pub color: Option<Color>,
}

impl RichText {
    /// How `text` looks in Windows' `html`, header included. `None` when it looks like nothing
    /// more than text.
    pub fn read(html: &[u8], text: &str) -> Option<Self> {
        // As much of the page as the text may match.
        let most = 2 * text.chars().count() + CATCH_UP;
        let glyphs = glyphs(&String::from_utf8_lossy(html), most);
        let followed = follow(text, &glyphs);
        let mut blocks = blocks(text, &followed, true);
        if blocks.len() > MOST_BLOCKS {
            blocks = self::blocks(text, &followed, false);
        }
        blocks
            .iter()
            .any(|block| block.kind != BlockKind::Text || !block.looks.is_empty())
            .then_some(Self { blocks })
    }
}

/// A character of the page, spaces left out.
#[derive(Clone, Copy)]
struct Glyph {
    char: char,
    look: Look,
    heading: u8,
    /// In this many lists.
    depth: u8,
    /// The first of a list's item.
    marker: Option<Marker>,
}

#[derive(Clone, Copy)]
enum Marker {
    Bullet,
    Number(u32),
    /// A menu's, whose items look like any text.
    Unseen,
}

/// A tag open where the page is read.
#[derive(Clone)]
struct Element {
    name: String,
    look: Look,
    heading: u8,
    depth: u8,
    hidden: bool,
    /// The marker of a list's next item.
    list: Option<Marker>,
}

fn glyphs(html: &str, most: usize) -> Vec<Glyph> {
    let mut glyphs = Vec::new();
    let mut open = vec![Element {
        name: String::new(),
        look: Look::default(),
        heading: 0,
        depth: 0,
        hidden: false,
        list: None,
    }];
    let mut marker = None;
    // What is around the copy only gives it its look.
    let mut copied = !html.contains("<!--StartFragment");
    let mut rest = html.find('<').map_or("", |header| &html[header..]);
    while !rest.is_empty() && glyphs.len() < most {
        let is_tag = rest.starts_with('<')
            && rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c));
        if !is_tag {
            let first = rest.chars().next().map_or(0, char::len_utf8);
            let end = rest[first..].find('<').map_or(rest.len(), |at| first + at);
            let parent = &open[open.len() - 1];
            if copied && !parent.hidden {
                for char in decode(&rest[..end]).chars().filter(|c| !is_blank(*c)) {
                    glyphs.push(Glyph {
                        char,
                        look: parent.look,
                        heading: parent.heading,
                        depth: parent.depth,
                        marker: marker.take(),
                    });
                }
            }
            rest = &rest[end..];
            continue;
        }
        if let Some(comment) = rest.strip_prefix("<!--") {
            let (comment, after) = comment.split_once("-->").unwrap_or((comment, ""));
            match comment.trim() {
                "StartFragment" => copied = true,
                "EndFragment" => break,
                _ => {}
            }
            rest = after;
            continue;
        }
        let (tag, after) = rest.split_at(tag_end(rest));
        rest = after;
        let lower = tag.to_ascii_lowercase();
        let closing = lower.starts_with("</");
        let name = lower
            .trim_start_matches(['<', '/'])
            .split(|c: char| c.is_whitespace() || matches!(c, '/' | '>'))
            .next()
            .unwrap_or_default();
        if closing {
            close(&mut open, name);
        } else if UNSEEN.contains(&name) {
            let end = format!("</{name}");
            let end = rest.to_ascii_lowercase().find(&end);
            rest = &rest[end.unwrap_or(rest.len())..];
        } else if !name.starts_with(['!', '?']) && !VOID.contains(&name) && !tag.ends_with("/>") {
            // An item left open ends where the next one starts.
            if name == "li"
                && let Some(last) = open
                    .iter()
                    .rfind(|element| element.name == "li" || element.list.is_some())
                && last.name == "li"
            {
                close(&mut open, name);
            }
            if name == "li" {
                marker = next_marker(&mut open);
            }
            let inside = tag.len() - usize::from(tag.ends_with('>'));
            let element = Element::new(
                &open[open.len() - 1],
                name,
                &tag[..inside],
                &lower[..inside],
            );
            open.push(element);
        }
    }
    glyphs
}

/// Closes the last tag open of this name, with those left open in it.
fn close(open: &mut Vec<Element>, name: &str) {
    if let Some(at) = open.iter().rposition(|element| element.name == name)
        && at > 0
    {
        open.truncate(at);
    }
}

/// The marker of the item that starts, in the last list open, if it has one. Copied without its
/// list, it has a bullet.
fn next_marker(open: &mut [Element]) -> Option<Marker> {
    match open.iter_mut().rev().find_map(|open| open.list.as_mut()) {
        Some(Marker::Number(next)) => {
            let number = *next;
            *next = number.saturating_add(1);
            Some(Marker::Number(number))
        }
        Some(Marker::Unseen) => None,
        Some(Marker::Bullet) | None => Some(Marker::Bullet),
    }
}

/// Where a tag ends, past its `>`: not the one in an attribute.
fn tag_end(html: &str) -> usize {
    let mut quote = None;
    for (at, c) in html.char_indices() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return at + 1,
            _ => {}
        }
    }
    html.len()
}

impl Element {
    fn new(parent: &Self, name: &str, tag: &str, lower: &str) -> Self {
        let mut element = Self {
            name: name.to_owned(),
            list: None,
            ..parent.clone()
        };
        let look = &mut element.look;
        match name {
            "b" | "strong" | "th" => look.bold = true,
            "i" | "em" | "cite" | "dfn" | "var" => look.italic = true,
            "u" | "ins" | "a" => look.underlined = true,
            "s" | "strike" | "del" => look.struck = true,
            "code" | "kbd" | "samp" | "tt" | "pre" => look.code = true,
            "font" => element.color(attribute(tag, lower, "color").unwrap_or_default()),
            "ul" => element.list = Some(Marker::Bullet),
            "ol" => {
                let start = attribute(tag, lower, "start").and_then(|start| start.parse().ok());
                element.list = Some(Marker::Number(start.unwrap_or(1)));
            }
            _ => {
                let level = name.strip_prefix('h').and_then(|level| level.parse().ok());
                if let Some(level @ 1..=6) = level {
                    element.heading = level;
                }
            }
        }
        if element.list.is_some() {
            element.depth = parent.depth.saturating_add(1);
        }
        for declaration in decode(attribute(tag, lower, "style").unwrap_or_default()).split(';') {
            if let Some((property, value)) = declaration.split_once(':') {
                let property = property.trim().to_ascii_lowercase();
                let value = value.trim().trim_end_matches("!important").trim();
                element.style(parent, &property, &value.to_ascii_lowercase());
            }
        }
        element
    }

    fn style(&mut self, parent: &Self, property: &str, value: &str) {
        let look = &mut self.look;
        match property {
            "font-weight" => match value {
                "bold" | "bolder" => look.bold = true,
                "normal" | "lighter" => look.bold = false,
                _ => {
                    look.bold = value
                        .parse()
                        .map_or(look.bold, |weight: f32| weight >= 600.)
                }
            },
            "font-style" if value == "normal" => look.italic = false,
            "font-style" if value.starts_with("italic") || value.starts_with("oblique") => {
                look.italic = true;
            }
            "font-family" => {
                look.code = value.contains("mono") && !value.contains("monotype")
                    || ["consolas", "courier", "menlo"]
                        .iter()
                        .any(|font| value.contains(font));
            }
            // Only its own: the tags around it still draw theirs.
            "text-decoration" | "text-decoration-line" if value.starts_with("none") => {
                look.underlined = parent.look.underlined;
                look.struck = parent.look.struck;
            }
            "text-decoration" | "text-decoration-line" => {
                look.underlined |= value.contains("underline");
                look.struck |= value.contains("line-through");
            }
            "color" => self.color(value),
            "display" => self.hidden |= value == "none",
            "list-style" | "list-style-type" if self.list.is_some() && value.contains("none") => {
                self.list = Some(Marker::Unseen);
                self.depth = parent.depth;
            }
            _ => {}
        }
    }

    /// Takes the color CSS writes so, unless it is not known.
    fn color(&mut self, value: &str) {
        let named = NAMED
            .iter()
            .find(|(name, _)| value.eq_ignore_ascii_case(name))
            .map(|(_, hex)| *hex);
        match value.to_ascii_lowercase().as_str() {
            "black" | "gray" | "grey" | "silver" | "white" | "windowtext" => {
                self.look.color = None;
            }
            _ => {
                if let Some(color) = Color::parse(named.unwrap_or(value)) {
                    self.look.color = color.on_dark();
                }
            }
        }
    }
}

/// Left out where the clip's text and the page are compared.
fn is_blank(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}'
        )
}

/// The text's characters found in the page, with where they are in the text.
fn follow<'a>(text: &str, glyphs: &'a [Glyph]) -> Vec<(usize, &'a Glyph)> {
    let chars: Vec<_> = text.char_indices().filter(|(_, c)| !is_blank(*c)).collect();
    let (mut chars, mut glyphs) = (&chars[..], glyphs);
    let mut followed = Vec::with_capacity(chars.len());
    let mut left = CATCH_UPS;
    while let ([(at, c), other_chars @ ..], [glyph, other_glyphs @ ..]) = (chars, glyphs) {
        if is_same(*c, glyph.char) {
            followed.push((*at, glyph));
            (chars, glyphs) = (other_chars, other_glyphs);
            continue;
        }
        let Some((skipped, unseen)) = catch_up(chars, glyphs).filter(|_| left > 0) else {
            break;
        };
        left -= 1;
        (chars, glyphs) = (&chars[skipped..], &glyphs[unseen..]);
    }
    followed
}

/// How many characters of each to skip for them to be the same again, as few as it takes.
fn catch_up(chars: &[(usize, char)], glyphs: &[Glyph]) -> Option<(usize, usize)> {
    let meet = |skipped: usize, unseen: usize| {
        let (Some(chars), Some(glyphs)) = (chars.get(skipped..), glyphs.get(unseen..)) else {
            return false;
        };
        !chars.is_empty()
            && (chars.len().min(glyphs.len()) >= SURE || chars.len() == glyphs.len())
            && chars
                .iter()
                .zip(glyphs)
                .take(SURE)
                .all(|((_, c), glyph)| is_same(*c, glyph.char))
    };
    (1..=CATCH_UP).find_map(|both| {
        (0..=both)
            .map(|skipped| (skipped, both - skipped))
            .find(|(skipped, unseen)| meet(*skipped, *unseen))
    })
}

/// Whatever their case: a page may show in capitals what it writes in small letters.
fn is_same(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

/// The text cut into its titles, its lists' items and the rest, or in one block unless they are
/// `told_apart`.
fn blocks(text: &str, mut followed: &[(usize, &Glyph)], told_apart: bool) -> Vec<Block> {
    let mut blocks: Vec<Lines> = Vec::new();
    let mut at = 0;
    for line in text.split('\n') {
        let end = at + line.len();
        let (inside, after) = followed.split_at(followed.partition_point(|(at, _)| *at < end));
        followed = after;
        // Of a line that starts with something else, as a bullet written in the text, only the
        // looks are taken.
        let start = at + line.find(|c| !is_blank(c)).unwrap_or(line.len());
        let first = inside
            .first()
            .filter(|(at, _)| told_apart && *at == start)
            .map(|(_, glyph)| *glyph);
        let kind = match first {
            Some(glyph) if glyph.heading > 0 => BlockKind::Heading(glyph.heading),
            Some(Glyph {
                depth,
                marker: Some(marker),
                ..
            }) => BlockKind::Item {
                // Copied without its list, it still is in one.
                depth: (*depth).max(1),
                marker: match marker {
                    Marker::Number(number) => format!("{number}.").into(),
                    Marker::Bullet | Marker::Unseen => "•".into(),
                },
            },
            _ => BlockKind::Text,
        };
        match blocks.last_mut() {
            Some(last)
                if kind == BlockKind::Text
                    && (last.kind == BlockKind::Text
                        // An item's other lines.
                        || matches!(last.kind, BlockKind::Item { .. })
                            && first.is_some_and(|glyph| glyph.depth > 0)) =>
            {
                last.range.end = end;
                last.followed.extend(inside);
            }
            _ => blocks.push(Lines {
                range: if kind == BlockKind::Text { at } else { start }..end,
                kind,
                followed: inside.to_vec(),
            }),
        }
        at = end + 1;
    }
    blocks
        .into_iter()
        .map(|lines| Block {
            looks: looks(text, &lines),
            text: text[lines.range].to_owned().into(),
            kind: lines.kind,
        })
        .collect()
}

/// A block, not cut out of the text yet.
struct Lines<'a> {
    kind: BlockKind,
    range: Range<usize>,
    followed: Vec<(usize, &'a Glyph)>,
}

/// How a block's parts look, those next to each other alike as one, the spaces between included.
fn looks(text: &str, lines: &Lines) -> Vec<(Range<usize>, Look)> {
    let mut looks: Vec<(Range<usize>, Look)> = Vec::new();
    for (at, glyph) in &lines.followed {
        let end = at + text[*at..].chars().next().map_or(0, char::len_utf8);
        match looks.last_mut() {
            Some((range, look))
                if *look == glyph.look && text[range.end..*at].chars().all(is_blank) =>
            {
                range.end = end;
            }
            _ => looks.push((*at..end, glyph.look)),
        }
    }
    looks.retain(|(_, look)| *look != Look::default());
    let start = lines.range.start;
    for (range, _) in &mut looks {
        *range = range.start - start..range.end - start;
    }
    looks
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each block as its kind and its text, what looks like something between brackets.
    fn read(html: &str, text: &str) -> Vec<String> {
        let html = format!(
            "Version:0.9\r\nStartHTML:0000000105\r\n<html><body>\r\n<!--StartFragment-->{html}\
             <!--EndFragment-->\r\n</body>\r\n</html>"
        );
        let Some(rich) = RichText::read(html.as_bytes(), text) else {
            return Vec::new();
        };
        let blocks = rich.blocks.iter().map(|block| {
            let mut shown = match &block.kind {
                BlockKind::Text => String::new(),
                BlockKind::Heading(level) => format!("h{level} "),
                BlockKind::Item { depth, marker } => format!("{depth}{marker} "),
            };
            let mut from = 0;
            for (range, look) in &block.looks {
                let marks = [
                    (look.bold, 'b'),
                    (look.italic, 'i'),
                    (look.underlined, 'u'),
                    (look.struck, 's'),
                    (look.code, 'c'),
                    (look.color.is_some(), '#'),
                ];
                let marks: String = marks.iter().filter(|(on, _)| *on).map(|(_, c)| c).collect();
                shown += &block.text[from..range.start];
                shown += &format!("[{marks}:{}]", &block.text[range.clone()]);
                from = range.end;
            }
            shown + &block.text[from..]
        });
        blocks.collect()
    }

    #[test]
    fn bold_italics_and_links_are_found_in_the_text() {
        let html = "<meta charset='utf-8'><p>Un <strong>été très</strong>\u{a0}<em>chaud</em> &amp; \
                    <a href=\"https://a.b/?x>1\">lien</a>, <del>non</del> <code>npm i</code></p>";
        assert_eq!(
            read(html, "Un été très chaud & lien, non npm i"),
            ["Un [b:été très] [i:chaud] & [u:lien], [s:non] [c:npm i]"]
        );
        assert!(read("<p>Rien de spécial</p>", "Rien de spécial").is_empty());
    }

    #[test]
    fn titles_and_lists_are_blocks_of_their_own() {
        let html = "<h2>Titre</h2><p>Texte</p><ul><li>un<li><b>deux</b><br>suite\
                    <ol start=3><li>trois</li><li>quatre</li></ol></li></ul><p>Fin</p>";
        let text = "Titre\n\nTexte\n\nun\ndeux\nsuite\ntrois\nquatre\n\nFin";
        assert_eq!(
            read(html, text),
            [
                "h2 Titre",
                "\nTexte\n",
                "1• un",
                "1• [b:deux]\nsuite",
                "23. trois",
                "24. quatre",
                "\nFin"
            ]
        );
        // Copied without its list, and a menu's, whose items have no marker.
        assert_eq!(read("<li>a</li><li>b</li>", "a\nb"), ["1• a", "1• b"]);
        let menu = "<ul style=\"list-style: none\"><li>a</li><li><b>b</b></li></ul>";
        assert_eq!(read(menu, "a\nb"), ["a\n[b:b]"]);
    }

    #[test]
    fn it_catches_up_where_the_text_and_the_page_differ() {
        // Bullets in the text, words the page hides, and capitals it shows.
        let html = "<ul><li>un <b>gras</b></li><li>deux</li></ul>\
                    <span style='display:none'>caché</span>\
                    <img alt='x'><span aria-hidden=true>zz</span><i>Fin du texte</i>";
        assert_eq!(
            read(html, " * un gras\n * deux\nFIN DU TEXTE"),
            [" * un [b:gras]\n * deux\n[i:FIN DU TEXTE]"]
        );
        assert!(read("<b>Autre chose</b>", "Rien à voir").is_empty());
        assert_eq!(read("<b>gras", "gras"), ["[b:gras]"]);
    }

    #[test]
    fn styles_come_before_tags_and_greys_are_no_color() {
        // As Google Docs, GitHub and Word write them.
        let docs = "<b style=\"font-weight:normal;\"><span style=\"font-weight:700;\
                    font-family:&quot;Arial&quot;;color:#000000\">a</span> \
                    <span style=\"color:rgb(204, 0, 0)\">b</span></b>";
        assert_eq!(read(docs, "a b"), ["[b:a] [#:b]"]);
        let link = "<a href='#' style='text-decoration: none; color: rgb(9, 105, 218)'>a</a> \
                    <u>b <span style='text-decoration:none'>c</span></u>";
        assert_eq!(read(link, "a b c"), ["[#:a] [u:b c]"]);
        let word = "<!--[if gte mso 9]><xml>x</xml><![endif]--><style>p {color:red}</style>\
                    <p class=MsoNormal><span style='color:red'>a<o:p></o:p></span> \
                    <span style='color:windowtext'>b</span></p>";
        assert_eq!(read(word, "a b"), ["[#:a] b"]);
        let code = "<div style=\"color: #cccccc;font-family: Consolas, 'Courier New', monospace\">\
                    <div><span style=\"color: #569cd6;\">let</span> a;</div></div>";
        assert_eq!(read(code, "let a;"), ["[c#:let] [c:a;]"]);
    }

    #[test]
    fn only_what_was_copied_is_compared() {
        let html =
            b"Version:0.9\r\n<body>Before<b><!--StartFragment-->a<!--EndFragment--></b>After";
        let rich = RichText::read(html, "a").unwrap();
        assert_eq!(rich.blocks[0].looks.len(), 1);
        // Neither a cut page nor a stray sign stops it.
        assert_eq!(read("1 < 2 <b>a</b> <", "1 < 2 a <"), ["1 < 2 [b:a] <"]);
        assert_eq!(read("<b>a</b><span style=\"", "a"), ["[b:a]"]);
        assert!(RichText::read(b"", "a").is_none());
        assert!(RichText::read(b"\xff\xfe<b>\xff", "a").is_none());
    }

    #[test]
    fn too_many_items_are_drawn_as_one_text() {
        let html: String = (0..400).map(|i| format!("<li><b>{i}</b></li>")).collect();
        let text: Vec<_> = (0..400).map(|i| i.to_string()).collect();
        let blocks = read(&format!("<ul>{html}</ul>"), &text.join("\n"));
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0].starts_with("[b:0\n1\n2"));
    }
}
