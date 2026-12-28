//! Newer versions of the app: looked for in the background, then downloaded, checked and
//! installed once the user asks for it.

use std::fmt;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use gpui::{App, AppContext, Context, Entity, EventEmitter, Global};
use minisign_verify::{PublicKey, Signature};
use storage::Store;
use ureq::Agent;

/// What the last release says of itself, written by `.github/workflows/release.yml`. A build made
/// to try an update looks elsewhere, and trusts another key.
const MANIFEST: &str = match option_env!("MIMIQ_UPDATE_URL") {
    Some(url) => url,
    None => "https://github.com/meetmimiq/mimiq/releases/latest/download/mimiq.json",
};
/// Of the minisign key that signs the releases: without its signature, nothing is installed. The
/// apps already installed trust no other: changing it cuts them off.
const PUBLIC_KEY: &str = match option_env!("MIMIQ_UPDATE_KEY") {
    Some(key) => key,
    None => "U0ziJVDHxJiA2VskY7ejmTAfEcmrbxZl0thilNESqA/sXuKeq6vTAIxl",
};
const NOTES: &str = "https://github.com/meetmimiq/mimiq/releases/tag/v";

/// Left to start in peace first.
const FIRST_CHECK: Duration = Duration::from_secs(15);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Offline, as when the computer has just started.
const CHECK_AGAIN: Duration = Duration::from_secs(10 * 60);
/// Asked by the user, it lasts at least this long: an answer at once looks like none.
const CHECK_SEEN_FOR: Duration = Duration::from_millis(900);
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const LARGEST_INSTALLER: u64 = 256 << 20;
const CHUNK: usize = 64 << 10;
/// The share of the progress the download is, before the installation.
const DOWNLOAD_SHARE: f32 = 0.9;
/// The new version closes this one well before.
const REPLACED_WITHIN: Duration = Duration::from_secs(20);

/// The version that ran last.
const VERSION: &str = "version";
/// The newer version the user didn't want, and when, in ms: "1.1.0 1798457630000".
const PUT_OFF: &str = "update_put_off";
/// It is offered again after this long.
const PUT_OFF_FOR: i64 = 7 * 24 * 60 * 60 * 1000;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Version([u32; 3]);

impl Version {
    pub fn read(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let mut number = || {
            let part = parts.next()?;
            let digits = !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
            digits.then(|| part.parse().ok()).flatten()
        };
        let version = Self([number()?, number()?, number()?]);
        parts.next().is_none().then_some(version)
    }

    /// The version running.
    pub fn of_app() -> Self {
        Self::read(env!("CARGO_PKG_VERSION")).expect("the app's version is three numbers")
    }

    fn full(self) -> String {
        let [major, minor, patch] = self.0;
        format!("{major}.{minor}.{patch}")
    }

    /// The page telling what it brings.
    pub fn notes(self) -> String {
        format!("{NOTES}{}", self.full())
    }

    fn installer(self) -> String {
        format!("Mimiq_{}_x64-setup.exe", self.full())
    }
}

/// As it is said: "1.1" rather than "1.1.0".
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}")?;
        if patch > 0 {
            write!(f, ".{patch}")?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct PutOff {
    version: Version,
    /// In ms since 1970.
    at: i64,
}

impl PutOff {
    fn read(text: &str) -> Option<Self> {
        let (version, at) = text.split_once(' ')?;
        Some(Self {
            version: Version::read(version)?,
            at: at.parse().ok()?,
        })
    }

    fn written(self) -> String {
        format!("{} {}", self.version.full(), self.at)
    }

    /// Whether `version` is still not to be offered. A clock set back doesn't make it longer.
    fn holds(self, version: Version, now: i64) -> bool {
        self.version == version && (0..PUT_OFF_FOR).contains(&(now - self.at))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Release {
    version: Version,
    url: String,
    /// Of the installer, as minisign writes it.
    signature: String,
}

impl Release {
    fn read(manifest: &str) -> Option<Self> {
        let manifest: serde_json::Value = serde_json::from_str(manifest).ok()?;
        let text = |key| manifest.get(key)?.as_str();
        Some(Self {
            version: Version::read(text("version")?)?,
            url: text("url")?.to_owned(),
            signature: text("signature")?.to_owned(),
        })
    }

    /// Whether this is the installer of this very version, signed by us: an older one, signed
    /// too, is refused.
    fn check(&self, installer: &[u8], key: &str) -> Result<(), String> {
        let key = PublicKey::from_base64(key).map_err(|error| error.to_string())?;
        let signature = Signature::decode(&self.signature).map_err(|error| error.to_string())?;
        key.verify(installer, &signature, false)
            .map_err(|error| error.to_string())?;
        let file = format!("file:{}", self.version.installer());
        if signature
            .trusted_comment()
            .split('\t')
            .any(|part| part == file)
        {
            Ok(())
        } else {
            Err("the signature is another version's".to_owned())
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    /// Nothing newer, as far as it knows.
    UpToDate,
    /// A newer version is there to install.
    Ready,
    /// Downloaded and installed this far, from 0 to 1.
    Updating(f32),
    /// The next launch is the new version's.
    Installed,
    /// The new version is about to close this one.
    Leaving,
}

/// The last time the user asked to look for a newer version.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Check {
    Never,
    Running,
    Done,
    Failed,
}

/// The update didn't work: the newer version can be tried again.
pub struct UpdateFailed;

/// The user asked for the update out of the companion, which is to start it.
pub struct UpdateAsked;

impl EventEmitter<UpdateFailed> for Updates {}
impl EventEmitter<UpdateAsked> for Updates {}

pub struct Updates {
    store: Store,
    installed: bool,
    stage: Stage,
    check: Check,
    release: Option<Release>,
    put_off: Option<PutOff>,
    updated: Option<Version>,
}

struct GlobalUpdates(Entity<Updates>);

impl Global for GlobalUpdates {}

pub(crate) fn init(cx: &mut App) {
    let updates = cx.new(|cx| {
        let store = crate::open_store();
        let last = store.setting(VERSION).ok().flatten();
        let put_off = store.setting(PUT_OFF).ok().flatten();
        let updates = Updates {
            installed: platform::is_installed(),
            stage: Stage::UpToDate,
            check: Check::Never,
            release: None,
            put_off: put_off.and_then(|put_off| PutOff::read(&put_off)),
            updated: updated(last.as_deref(), Version::of_app()),
            store,
        };
        updates.save(VERSION, &Version::of_app().full());
        if updates.installed {
            look_for_updates(cx);
        }
        updates
    });
    cx.set_global(GlobalUpdates(updates));
}

/// The version running, if an older one ran `last`.
fn updated(last: Option<&str>, now: Version) -> Option<Version> {
    (Version::read(last?)? < now).then_some(now)
}

fn look_for_updates(cx: &mut Context<Updates>) {
    cx.spawn(async move |this, cx| {
        let executor = cx.background_executor().clone();
        executor.timer(FIRST_CHECK).await;
        executor
            .spawn(async { platform::delete_replaced() })
            .detach();
        loop {
            let mut wait = CHECK_EVERY;
            match executor.spawn(async { latest() }).await {
                Ok(Some(release)) => {
                    if this.update(cx, |this, cx| this.found(release, cx)).is_err() {
                        break;
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    eprintln!("mimiq: newer versions could not be looked for ({error})");
                    wait = CHECK_AGAIN;
                }
            }
            executor.timer(wait).await;
        }
    })
    .detach();
}

impl Updates {
    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalUpdates>().0.clone()
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// Whether this copy was installed: it is the only one an update can replace.
    pub fn can_update(&self) -> bool {
        self.installed
    }

    pub fn last_check(&self) -> Check {
        self.check
    }

    /// Looks for a newer version now.
    pub fn check(&mut self, cx: &mut Context<Self>) {
        let idle = matches!(self.stage, Stage::UpToDate | Stage::Ready);
        if !self.installed || !idle || self.check == Check::Running {
            return;
        }
        self.check = Check::Running;
        cx.notify();
        let executor = cx.background_executor();
        let seen = executor.timer(CHECK_SEEN_FOR);
        let latest = executor.spawn(async { latest() });
        cx.spawn(async move |this, cx| {
            let latest = latest.await;
            seen.await;
            let _ = this.update(cx, |this, cx| {
                match latest {
                    Ok(release) => {
                        this.check = Check::Done;
                        if let Some(release) = release {
                            this.found(release, cx);
                        }
                    }
                    Err(error) => {
                        eprintln!("mimiq: newer versions could not be looked for ({error})");
                        this.check = Check::Failed;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Has the companion start the update.
    pub fn ask(&self, cx: &mut Context<Self>) {
        if self.stage == Stage::Ready {
            cx.emit(UpdateAsked);
        }
    }

    /// The newer version, if there is one.
    pub fn version(&self) -> Option<Version> {
        self.release.as_ref().map(|release| release.version)
    }

    /// Whether the user doesn't want to hear of the newer version for now.
    pub fn is_put_off(&self) -> bool {
        self.put_off
            .zip(self.version())
            .is_some_and(|(put_off, version)| put_off.holds(version, crate::now()))
    }

    /// The version running, if this is its first launch, after an update.
    pub fn updated(&self) -> Option<Version> {
        self.updated
    }

    fn found(&mut self, release: Release, cx: &mut Context<Self>) {
        let newer = release.version > Version::of_app();
        if newer && matches!(self.stage, Stage::UpToDate | Stage::Ready) {
            self.stage = Stage::Ready;
            self.release = Some(release);
            cx.notify();
        }
    }

    /// Not offered again for a while, unless there is an even newer one.
    pub fn put_off(&mut self, cx: &mut Context<Self>) {
        let Some(version) = self.version() else {
            return;
        };
        let put_off = PutOff {
            version,
            at: crate::now(),
        };
        self.put_off = Some(put_off);
        self.save(PUT_OFF, &put_off.written());
        cx.notify();
    }

    /// Downloads and installs the newer version, over this one that goes on running.
    pub fn start(&mut self, cx: &mut Context<Self>) {
        let (Stage::Ready, Some(release)) = (self.stage, self.release.clone()) else {
            return;
        };
        self.stage = Stage::Updating(0.);
        cx.notify();
        let (progress, mut progressed) = unbounded();
        let install = cx.background_executor().spawn(async move {
            let installer = download(&release, |done| {
                let _ = progress.unbounded_send(done * DOWNLOAD_SHARE);
            })?;
            let installed = platform::install_update(&installer);
            let _ = std::fs::remove_file(&installer);
            if installed {
                Ok(())
            } else {
                Err("the installer failed".to_owned())
            }
        });
        cx.spawn(async move |this, cx| {
            while let Some(done) = progressed.next().await {
                let _ = this.update(cx, |this, cx| {
                    this.stage = Stage::Updating(done);
                    cx.notify();
                });
            }
            let installed = install.await;
            let _ = this.update(cx, |this, cx| match installed {
                Ok(()) => {
                    this.stage = Stage::Installed;
                    cx.notify();
                }
                Err(error) => this.fail(&error, cx),
            });
        })
        .detach();
    }

    /// Launches the new version once it is installed: it closes this one as soon as it can take
    /// its place.
    pub fn restart(&mut self, cx: &mut Context<Self>) {
        if self.stage != Stage::Installed {
            return;
        }
        if !platform::launch_update() {
            self.fail("the new version could not be launched", cx);
            return;
        }
        self.stage = Stage::Leaving;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REPLACED_WITHIN).await;
            let _ = this.update(cx, |this, cx| {
                this.fail("the new version did not start", cx);
            });
        })
        .detach();
    }

    fn fail(&mut self, error: &str, cx: &mut Context<Self>) {
        eprintln!("mimiq: the update failed ({error})");
        self.stage = Stage::Ready;
        cx.emit(UpdateFailed);
        cx.notify();
    }

    fn save(&self, key: &str, value: &str) {
        if let Err(error) = self.store.set_setting(key, value) {
            eprintln!("mimiq: the {key} setting was not saved ({error})");
        }
    }
}

fn agent(timeout: Duration) -> Agent {
    Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .into()
}

/// The last release, or `None` when there is none for this app.
fn latest() -> Result<Option<Release>, String> {
    match agent(CHECK_TIMEOUT).get(MANIFEST).call() {
        Ok(mut response) => {
            let manifest = response
                .body_mut()
                .read_to_string()
                .map_err(|error| error.to_string())?;
            Release::read(&manifest)
                .map(Some)
                .ok_or_else(|| "the manifest could not be read".to_owned())
        }
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// Downloads the installer, telling how far it is from 0 to 1, and saves it once its signature is
/// checked.
fn download(release: &Release, progress: impl Fn(f32)) -> Result<PathBuf, String> {
    let mut response = agent(DOWNLOAD_TIMEOUT)
        .get(&release.url)
        .call()
        .map_err(|error| error.to_string())?;
    let size = response.body().content_length();
    let body = response.body_mut().as_reader().take(LARGEST_INSTALLER);
    let installer = read(body, size, progress).map_err(|error| error.to_string())?;
    release.check(&installer, PUBLIC_KEY)?;
    let path = std::env::temp_dir().join(release.version.installer());
    std::fs::write(&path, installer).map_err(|error| error.to_string())?;
    Ok(path)
}

fn read(
    mut body: impl Read,
    size: Option<u64>,
    progress: impl Fn(f32),
) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut chunk = vec![0; CHUNK];
    loop {
        let read = body.read(&mut chunk)?;
        if read == 0 {
            return Ok(bytes);
        }
        bytes.extend_from_slice(&chunk[..read]);
        if let Some(size) = size.filter(|size| *size > 0) {
            progress((bytes.len() as f32 / size as f32).min(1.));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    // Made with a key of their own: `minisign -G -W`, then `minisign -S`.
    const KEY: &str = "U0ypivf6XY7GUW/EjdjrM2T+aZvi6vd6uJeS+3VCvwVWZk9KwKp/ekhU";
    const INSTALLER: &[u8] = b"hello\n";
    const SIGNATURE: &str = include_str!("../fixtures/hello.minisig2");

    fn version(text: &str) -> Version {
        Version::read(text).unwrap()
    }

    /// Git may have changed its line ends.
    fn signature() -> String {
        SIGNATURE.replace("\r\n", "\n")
    }

    fn release(text: &str) -> Release {
        Release {
            version: version(text),
            url: "https://example.com/setup.exe".to_owned(),
            signature: signature(),
        }
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(version("1.10.0") > version("1.9.3"));
        assert!(version("2.0.0") > version("1.99.99"));
        for wrong in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "v1.2.3",
            "1.2.3-beta",
            "1..3",
            "1.+2.3",
        ] {
            assert_eq!(Version::read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn versions_are_said_short() {
        for (full, said) in [("1.1.0", "1.1"), ("0.1.2", "0.1.2"), ("2.0.0", "2.0")] {
            assert_eq!(version(full).to_string(), said);
            assert_eq!(version(full).full(), full);
        }
        assert!(version("1.1.0").notes().ends_with("/tag/v1.1.0"));
    }

    #[test]
    fn only_an_update_has_news() {
        let now = version("1.1.0");
        assert_eq!(updated(Some("1.0.4"), now), Some(now));
        // The first launch, the same version again, and an older one put back.
        for last in [None, Some("1.1.0"), Some("1.2.0"), Some("?")] {
            assert_eq!(updated(last, now), None, "{last:?}");
        }
    }

    #[test]
    fn a_version_put_off_is_back_after_a_week() {
        let put_off = PutOff {
            version: version("1.1.0"),
            at: 1_798_457_630_000,
        };
        assert_eq!(PutOff::read(&put_off.written()), Some(put_off));
        let after = |ms| put_off.holds(version("1.1.0"), put_off.at + ms);
        assert!(after(0) && after(PUT_OFF_FOR - 1));
        assert!(!after(PUT_OFF_FOR) && !after(-1));
        assert!(!put_off.holds(version("1.2.0"), put_off.at));
        for wrong in ["", "1.1.0", "1.1.0 ", "1.1 5", "1.1.0 soon"] {
            assert_eq!(PutOff::read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn reads_what_a_release_says() {
        let manifest = r#"{"version": "1.1.0", "url": "https://example.com/setup.exe",
            "signature": "signed", "later": 1}"#;
        let read = Release::read(manifest).unwrap();
        assert_eq!(read.version, version("1.1.0"));
        assert_eq!(read.signature, "signed");
        for wrong in ["", "[]", r#"{"version": "1.1.0"}"#, r#"{"version": 1}"#] {
            assert_eq!(Release::read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn installs_only_what_is_signed_for_this_version() {
        assert_eq!(release("1.1.0").check(INSTALLER, KEY), Ok(()));
        assert!(release("1.1.0").check(b"hellO\n", KEY).is_err());
        assert!(release("1.1.0").check(INSTALLER, PUBLIC_KEY).is_err());
        // An older installer given for a newer one.
        assert!(release("1.2.0").check(INSTALLER, KEY).is_err());
        let mut renamed = release("1.2.0");
        renamed.signature = signature().replace("1.1.0", "1.2.0");
        assert_ne!(renamed.signature, signature());
        assert!(renamed.check(INSTALLER, KEY).is_err());
    }

    #[test]
    fn the_key_of_the_releases_can_be_read() {
        assert!(PublicKey::from_base64(PUBLIC_KEY).is_ok());
    }

    #[test]
    fn tells_how_far_the_download_is() {
        let body = vec![7; CHUNK * 3];
        let told = RefCell::new(Vec::new());
        let tell = |done| told.borrow_mut().push(done);
        let bytes = read(body.as_slice(), Some(body.len() as u64), tell).unwrap();
        assert_eq!(bytes, body);
        let told = told.into_inner();
        assert!(told.is_sorted() && told.last() == Some(&1.), "{told:?}");
        // The server may not say how long it is.
        read(body.as_slice(), None, |_| panic!("unknown")).unwrap();
    }
}
