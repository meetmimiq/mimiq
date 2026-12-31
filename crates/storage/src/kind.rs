use std::path::Path;

use crate::code;
use crate::color::Color;

/// How most sites' names end, without the endings seen more often on files (`.rs`, `.sh`, `.app`)
/// or in code (`.id`, `.name`, `.info`).
const COMMON_TLDS: [&str; 50] = [
    "ai", "au", "be", "br", "ca", "ch", "cn", "co", "com", "cz", "de", "dev", "dk", "edu", "es",
    "eu", "fi", "fm", "fr", "gg", "gle", "gov", "gr", "hu", "ie", "io", "it", "jp", "kr", "lu",
    "ly", "mx", "net", "nl", "no", "nz", "org", "ro", "ru", "se", "sg", "tech", "tr", "tv", "tw",
    "ua", "uk", "us", "xyz", "za",
];
/// How the words of a link made for one person begin: `verif` for `verify` and `verification`.
const PRIVATE_WORDS: [&str; 10] = [
    "activat",
    "confirm",
    "invit",
    "login",
    "magic",
    "reset",
    "signin",
    "token",
    "unsubscribe",
    "verif",
];
/// The parameters holding a secret, whose names say nothing elsewhere in a link.
const PRIVATE_PARAMETERS: [&str; 3] = ["code", "key", "otp"];
/// How many random characters make a secret: more than a video's or a song's id.
const SECRET_LENGTH: usize = 24;

/// What a clip holds: an image, files, or text whose kind is guessed when it is copied.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Text,
    Link,
    Color,
    Code,
    Image,
    /// Where the files copied are, one path per line: the files themselves are not kept.
    Files,
}

impl Kind {
    /// The kind of a text clip.
    pub fn of(text: &str) -> Self {
        let text = text.trim();
        if Color::parse(text).is_some() {
            Self::Color
        } else if is_link(text) {
            Self::Link
        } else if code::is_code(text) {
            Self::Code
        } else {
            Self::Text
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Link => "link",
            Self::Color => "color",
            Self::Code => "code",
            Self::Image => "image",
            Self::Files => "files",
        }
    }

    pub(crate) fn read(value: &str) -> Self {
        match value {
            "link" => Self::Link,
            "color" => Self::Color,
            "code" => Self::Code,
            "image" => Self::Image,
            "files" => Self::Files,
            _ => Self::Text,
        }
    }

    /// The paths of a `Files` clip.
    pub fn paths(text: &str) -> impl Iterator<Item = &Path> {
        text.lines().map(Path::new)
    }

    /// The address of a `Link` clip, with a scheme: `https://github.com/zed` for
    /// `github.com/zed`.
    pub fn address(text: &str) -> String {
        let text = text.trim();
        if text.contains("://") {
            text.to_owned()
        } else {
            format!("https://{text}")
        }
    }

    /// Whether a link's page can be opened to preview it. One that looks private never is: it may
    /// work only once.
    pub fn has_preview(text: &str) -> bool {
        let text = text.trim();
        is_link(text) && !looks_private(text)
    }

    /// The site of a `Link` clip, in lowercase: `github.com` for `https://GitHub.com/zed`.
    pub fn host(text: &str) -> Option<String> {
        let text = text.trim();
        is_link(text).then(|| host(text).to_lowercase())
    }

    /// The color of a `Color` clip, as `0xRRGGBBAA`: hex, `rgb()`, `hsl()`, `oklch()`…
    pub fn color(text: &str) -> Option<u32> {
        Color::parse(text).map(Color::rgba)
    }
}

/// The site of a web page, as its address names it, without `www.`: `github.com`.
pub fn site(page: &str) -> Option<String> {
    let authority = host(page.trim()).split(['?', '#']).next()?;
    let host = authority
        .rsplit('@')
        .next()?
        .split(':')
        .next()?
        .to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    (!host.is_empty()).then(|| host.to_owned())
}

/// A web address: `https://docs.rs`, or without its scheme when nothing else is written that way,
/// `github.com/zed-industries/zed`. Its site is asked for its icon, so `main.rs` or an API key
/// must not be taken for one.
fn is_link(text: &str) -> bool {
    if text.chars().any(char::is_whitespace) {
        return false;
    }
    let host = host(text).to_lowercase();
    let labels: Vec<_> = host.split('.').collect();
    let has_scheme = without_scheme(text).len() < text.len();
    let is_known = has_scheme
        || labels[0] == "www"
        || labels.last().is_some_and(|tld| COMMON_TLDS.contains(tld));
    is_known
        && labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && label
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        })
        && labels
            .last()
            .is_some_and(|tld| tld.chars().any(char::is_alphabetic))
}

fn host(link: &str) -> &str {
    without_scheme(link).split('/').next().unwrap_or_default()
}

fn without_scheme(link: &str) -> &str {
    link.strip_prefix("https://")
        .or_else(|| link.strip_prefix("http://"))
        .unwrap_or(link)
}

/// Whether what follows a link's site reads as made for one person: a password to reset, an
/// invitation, a secret.
fn looks_private(link: &str) -> bool {
    let Some((_, rest)) = without_scheme(link).split_once('/') else {
        return false;
    };
    let rest_lower = rest.to_ascii_lowercase();
    let private_word = rest_lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| {
            word.ends_with("token")
                || PRIVATE_WORDS
                    .iter()
                    .any(|private| word.starts_with(private))
        });
    let private_parameter = rest_lower
        .split(['?', '&', '#'])
        .skip(1)
        .filter_map(|parameter| parameter.split('=').next())
        .any(|name| PRIVATE_PARAMETERS.contains(&name));
    private_word || private_parameter || has_secret(rest)
}

/// Whether a part of a link is mostly random. Its words are told apart, for a title ending with
/// a short id not to be taken for a secret.
fn has_secret(text: &str) -> bool {
    let is_random = |word: &&str| {
        word.contains(|c: char| c.is_ascii_digit())
            && word.contains(|c: char| c.is_ascii_alphabetic())
    };
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
        .any(|part| {
            let random = part.split(['-', '_']).filter(is_random);
            random.map(str::len).sum::<usize>() >= SECRET_LENGTH
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_the_kind() {
        assert_eq!(Kind::of("#7C5CFF"), Kind::Color);
        assert_eq!(Kind::of("#fff"), Kind::Color);
        assert_eq!(
            Kind::of("https://github.com/zed-industries/zed"),
            Kind::Link
        );
        assert_eq!(Kind::of("meetmimiq.com"), Kind::Link);
        assert_eq!(
            Kind::of("cargo add rusqlite --features bundled"),
            Kind::Code
        );
        assert_eq!(Kind::of("fn main() { }"), Kind::Code);
        assert_eq!(Kind::of("12 rue des Lilas, 75011 Paris"), Kind::Text);
        assert_eq!(Kind::of("3.14"), Kind::Text);
        assert_eq!(Kind::of("#7C5CFZ"), Kind::Text);
        assert_eq!(Kind::of("rgb(124, 92, 255)"), Kind::Color);
        assert_eq!(Kind::of("oklch(0.7 0.15 30)"), Kind::Color);
        assert_eq!(Kind::of("Rendez-vous demain ; 14h"), Kind::Text);
    }

    #[test]
    fn a_link_names_its_host() {
        assert_eq!(
            Kind::host("https://GitHub.com/zed-industries/zed").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            Kind::host("meetmimiq.com").as_deref(),
            Some("meetmimiq.com")
        );
        assert_eq!(Kind::host("hello world"), None);
    }

    #[test]
    fn a_link_has_its_scheme_or_reads_as_a_site() {
        for text in [
            " https://github.com/zed\n",
            "http://example.com",
            "https://docs.rs/gpui",
            "https://mimiq.app",
            "nuxt.com",
            "GitHub.COM/zed",
            "youtu.be/dQw4w9WgXcQ",
            "example.xyz",
            "www.example.shop",
            "WWW.Example.app/docs",
        ] {
            assert_eq!(Kind::of(text), Kind::Link, "{text}");
        }
        for text in [
            "main.rs",
            "README.md",
            "Mimiq.app",
            "user.name",
            "console.info",
            "i.e",
            "www",
            "Summer.Holiday-42x",
            "SG.abcDEF123.ghiJKL456",
            "ftp://example.com",
            "https://",
            "see https://github.com",
        ] {
            assert_ne!(Kind::of(text), Kind::Link, "{text}");
            assert_eq!(Kind::host(text), None, "{text}");
        }
    }

    #[test]
    fn a_private_link_has_no_preview() {
        for link in [
            "https://nuxt.com",
            "nuxt.com",
            "https://nuxt.com/docs/getting-started/introduction",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT",
            "https://medium.com/@someone/a-title-that-is-rather-long-3f2a1b4c5d6e",
            "https://example.com/iphone15-vs-iphone16-vs-pixel9",
            "https://example.com/presets",
        ] {
            assert!(Kind::has_preview(link), "{link}");
        }
        for link in [
            "main.rs",
            "https://site.com/reset?token=abc123",
            "site.com/reset?token=abc123",
            "https://site.com/account/verify-email/42",
            "https://site.com/Invitation/42",
            "https://site.com/hello?accessToken=42",
            "https://site.com/callback?state=1&code=123456",
            "https://site.com/s/9f86d081884c7d659a2feaa0c55ad015",
            "https://site.com/s/3f2504e0-4f89-41d3-9a0c-0305e82c3301",
            "https://site.com/s/pX27zsMN2ViQKta1bGfLmVJE_kT93x-Qa81LmPz04cd",
        ] {
            assert!(!Kind::has_preview(link), "{link}");
        }
    }

    #[test]
    fn reads_short_and_long_hex_colors() {
        assert_eq!(Kind::color("#7C5CFF"), Some(0x7c5cffff));
        assert_eq!(Kind::color("#fa0"), Some(0xffaa00ff));
        assert_eq!(Kind::color("#7C5CFF80"), Some(0x7c5cff80));
    }

    #[test]
    fn a_page_is_from_its_site() {
        assert_eq!(
            site("https://www.GitHub.com/zed-industries/zed?tab=readme").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            site("http://localhost:3000#top").as_deref(),
            Some("localhost")
        );
        assert_eq!(site("https://me@docs.rs/gpui").as_deref(), Some("docs.rs"));
        assert_eq!(site("https://"), None);
    }
}
