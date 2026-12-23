//! The settings' controls, pills: a choice among a few and a button.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnimationExt, AnimationPhase, App, Bounds, Div, ElementId, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Pixels, SharedString, SpringAnimation, Stateful,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::{ActiveTheme, motion};

/// From the pill to what slides in it.
const INSET: f32 = 5.;
const PADDING: f32 = 16.;
const TEXT: f32 = 15.;

/// One choice among a few, side by side: `on_select` gets the chosen value.
pub fn segmented<T: Copy + PartialEq + 'static>(
    id: impl Into<SharedString>,
    options: &[(T, SharedString)],
    selected: T,
    window: &mut Window,
    cx: &mut App,
    on_select: impl Fn(T, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let colors = cx.theme().colors;
    let id = id.into();
    // Where the segments were last drawn, for the pill sliding behind the chosen one.
    let drawn = window
        .use_keyed_state(id.clone(), cx, |_, _| {
            Rc::new(RefCell::new(Vec::<Bounds<Pixels>>::new()))
        })
        .read(cx)
        .clone();
    let (lefts, widths): (Vec<f32>, Vec<f32>) = {
        let drawn = drawn.borrow();
        let first = drawn.first().map_or(px(0.), |segment| segment.origin.x);
        drawn
            .iter()
            .map(|segment| {
                (
                    f32::from(segment.origin.x - first),
                    f32::from(segment.size.width),
                )
            })
            .unzip()
    };
    // Nothing measured on the first frame: the chosen segment is filled in by itself.
    let measured = widths.len() == options.len();
    let chosen = options.iter().position(|(value, _)| *value == selected);
    let pill = measured && chosen.is_some();
    let options = options.to_vec();
    let count = options.len();
    let on_select = Rc::new(on_select);
    let inner =
        div()
            .relative()
            .flex()
            .h_full()
            .on_children_prepainted(move |bounds, window, _| {
                // The segments come last, after the pill.
                let segments = &bounds[bounds.len().saturating_sub(count)..];
                let mut drawn = drawn.borrow_mut();
                if drawn.as_slice() != segments {
                    *drawn = segments.to_vec();
                    window.refresh();
                }
            });

    div()
        .id(id.clone())
        .flex_none()
        .h(cx.theme().metrics.control)
        .p(px(INSET))
        .rounded_full()
        .bg(colors.control)
        .child(inner.with_spring(
            "pill",
            SpringAnimation::new(motion::SLIDE).to(chosen.unwrap_or_default() as f32),
            move |inner, phase| {
                inner
                    .when(pill, |inner| {
                        inner.child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left(px(along(&lefts, phase)))
                                .w(px(along(&widths, phase)))
                                .rounded_full()
                                .bg(colors.knob),
                        )
                    })
                    .children(options.into_iter().enumerate().map(|(i, (value, label))| {
                        let is_chosen = chosen == Some(i);
                        // How much of the pill is behind this segment.
                        let covered = if pill {
                            (1. - (phase - i as f32).abs()).clamp(0., 1.)
                        } else {
                            f32::from(u8::from(is_chosen))
                        };
                        let on_select = on_select.clone();
                        div()
                            .id(ElementId::NamedInteger(id.clone(), i as u64))
                            .flex()
                            .items_center()
                            .px(px(PADDING))
                            .rounded_full()
                            .text_size(px(TEXT))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(
                                AnimationPhase(covered)
                                    .interpolate(colors.control_text, colors.control_on_text),
                            )
                            .when(is_chosen && !pill, |segment| segment.bg(colors.knob))
                            .when(!is_chosen, |segment| {
                                segment
                                    .cursor_pointer()
                                    .hover(|segment| segment.text_color(colors.knob))
                                    .on_click(move |_, window, cx| on_select(value, window, cx))
                            })
                            .child(label)
                    }))
            },
        ))
}

/// The value at a fractional index, carried on past both ends.
fn along(values: &[f32], phase: f32) -> f32 {
    match values {
        [] => 0.,
        [only] => *only,
        _ => {
            let i = (phase.max(0.) as usize).min(values.len() - 2);
            values[i] + (values[i + 1] - values[i]) * (phase - i as f32)
        }
    }
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &App,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let colors = cx.theme().colors;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .h(cx.theme().metrics.control)
        .px(px(INSET + PADDING))
        .rounded_full()
        .cursor_pointer()
        .text_size(px(TEXT))
        .font_weight(FontWeight::MEDIUM)
        .text_color(colors.knob)
        .bg(colors.control)
        .hover(move |button| button.bg(colors.control_hover))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fractional_index_falls_between_neighbours() {
        let values = [0., 10., 30.];
        for (phase, expected) in [(0.5, 5.), (1.5, 20.), (2.1, 32.), (-0.1, -1.)] {
            assert!((along(&values, phase) - expected).abs() < 1e-4);
        }
        assert_eq!(along(&[7.], 3.), 7.);
    }
}
