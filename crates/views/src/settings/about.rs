//! The About poster's update button: it looks for a newer version, then fills up as it installs it.

use gpui::{Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px};
use state::{Check, Stage, Updates};
use ui::{ActiveTheme, Spring};

use crate::companion::motion;
use crate::companion::offer::filled_pill;

/// Where its code is.
pub const SOURCE: &str = "https://github.com/meetmimiq/mimiq";

const WIDTH: f32 = 184.;
const TEXT: f32 = 15.;

/// What there is to say of the updates.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Said {
    /// Nobody asked yet.
    Unknown,
    /// Run from where it was built.
    NotInstalled,
    Checking,
    UpToDate,
    CheckFailed,
    Ready,
    Updating,
}

impl Said {
    pub fn of(updates: &Updates) -> Self {
        Self::new(updates.can_update(), updates.stage(), updates.last_check())
    }

    fn new(can_update: bool, stage: Stage, check: Check) -> Self {
        match (stage, check) {
            _ if !can_update => Self::NotInstalled,
            (Stage::Updating(_) | Stage::Installed | Stage::Leaving, _) => Self::Updating,
            (_, Check::Running) => Self::Checking,
            (Stage::Ready, _) => Self::Ready,
            (Stage::UpToDate, Check::Never) => Self::Unknown,
            (Stage::UpToDate, Check::Done) => Self::UpToDate,
            (Stage::UpToDate, Check::Failed) => Self::CheckFailed,
        }
    }

    /// Whether a click on the button does something.
    pub fn can_act(self) -> bool {
        !matches!(self, Self::NotInstalled | Self::Checking | Self::Updating)
    }
}

pub struct Progress {
    pub said: Said,
    /// The last update didn't work.
    pub failed: bool,
    fill: Spring,
}

impl Progress {
    pub fn new(updates: &Updates) -> Self {
        Self {
            said: Said::of(updates),
            failed: false,
            fill: Spring::new(filled(updates.stage()), motion::FILL),
        }
    }

    /// What it said before, if it says something else now.
    pub fn follow(&mut self, updates: &Updates) -> Option<Said> {
        let said = Said::of(updates);
        let before = std::mem::replace(&mut self.said, said);
        if said == Said::Updating && before != said {
            self.fill.jump(0.);
        }
        self.fill.to(filled(updates.stage()));
        if before == said {
            return None;
        }
        self.failed = before == Said::Updating;
        Some(before)
    }

    pub fn step(&mut self, dt: f32) {
        self.fill.step(dt);
    }

    /// How full the button is, from 0 to 1.
    pub fn fill(&self) -> f32 {
        self.fill.value().clamp(0., 1.)
    }

    pub fn note(&self) -> &'static str {
        match self.said {
            Said::NotInstalled => "This copy was not installed: it doesn't update.",
            Said::Unknown | Said::Checking => "Mimiq also looks for updates on its own.",
            Said::UpToDate => "You have the latest version.",
            Said::CheckFailed => "It could not look for updates. Are you online?",
            Said::Ready if self.failed => "The update didn't work. Try again in a moment.",
            Said::Ready => "A newer version is ready. Your clips and settings stay.",
            Said::Updating => "Mimiq comes back on its own once it is done.",
        }
    }

    pub fn button<T: 'static>(
        &self,
        updates: &Updates,
        act: impl Fn(&mut T, &mut Context<T>) + 'static,
        cx: &Context<T>,
    ) -> Option<Stateful<Div>> {
        let label: SharedString = match (self.said, updates.version()) {
            (Said::NotInstalled, _) => return None,
            (Said::Ready, Some(version)) => format!("Update to {version}").into(),
            (Said::Checking, _) => "Checking…".into(),
            (Said::Updating, _) => "Updating…".into(),
            (Said::CheckFailed, _) => "Try again".into(),
            _ => "Check for updates".into(),
        };
        let colors = cx.theme().colors;
        let height = f32::from(cx.theme().metrics.control);
        let pill = pill(height);
        Some(match self.said {
            Said::Updating => pill
                .bg(colors.control)
                .text_color(colors.text)
                .child(label.clone())
                .children(filled_pill(
                    [WIDTH, height],
                    [0., self.fill()],
                    label,
                    &colors,
                )),
            Said::Checking => pill
                .bg(colors.control)
                .text_color(colors.control_text)
                .child(label),
            Said::Ready => pill
                .bg(colors.control_on)
                .text_color(colors.control_on_text)
                .cursor_pointer()
                .hover(move |pill| pill.bg(colors.knob))
                .on_click(cx.listener(move |this, _, _, cx| act(this, cx)))
                .child(label),
            _ => pill
                .bg(colors.control)
                .text_color(colors.knob)
                .cursor_pointer()
                .hover(move |pill| pill.bg(colors.control_hover))
                .on_click(cx.listener(move |this, _, _, cx| act(this, cx)))
                .child(label),
        })
    }
}

fn pill(height: f32) -> Stateful<Div> {
    div()
        .id("update")
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(WIDTH))
        .h(px(height))
        .rounded_full()
        .text_size(px(TEXT))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
}

fn filled(stage: Stage) -> f32 {
    match stage {
        Stage::UpToDate | Stage::Ready => 0.,
        Stage::Updating(done) => done,
        Stage::Installed | Stage::Leaving => 1.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHECKS: [Check; 4] = [Check::Never, Check::Running, Check::Done, Check::Failed];

    #[test]
    fn a_copy_that_is_not_installed_never_updates() {
        for check in CHECKS {
            for stage in [Stage::UpToDate, Stage::Ready, Stage::Updating(0.5)] {
                let said = Said::new(false, stage, check);
                assert!(said == Said::NotInstalled && !said.can_act());
            }
        }
    }

    #[test]
    fn an_update_goes_before_any_check() {
        for check in CHECKS {
            for stage in [Stage::Updating(0.5), Stage::Installed, Stage::Leaving] {
                assert_eq!(Said::new(true, stage, check), Said::Updating);
            }
        }
        // A newer version found earlier is still there when the last check fails.
        let said = Said::new(true, Stage::Ready, Check::Failed);
        assert_eq!(said, Said::Ready);
        assert!(said.can_act());
        assert_eq!(
            Said::new(true, Stage::UpToDate, Check::Done),
            Said::UpToDate
        );
    }
}
