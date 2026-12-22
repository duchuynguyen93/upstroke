//! The Switch, Board and Mix tabs.

use gpui_kit::prelude::*;
use gpui_kit::*;
use upstroke_sound::{CapMaterial, PlateMaterial, Source, SwitchKind, Timbre};
use upstroke_ui::theme::{self, Role, StyledExt};
use upstroke_ui::{FieldRow, ParamSlider, Segmented, Switch};

use crate::args::Tab;
use crate::knobs::{self, Knob};
use crate::output_tab;
use crate::texts;
use crate::view::MainView;

/// Split into two columns, filling the left one first.
pub fn columns(mut items: Vec<AnyElement>) -> Div {
    let right = items.split_off(items.len().div_ceil(2));
    two_columns(items, right)
}

pub fn two_columns(left: Vec<AnyElement>, right: Vec<AnyElement>) -> Div {
    let column = |items: Vec<AnyElement>| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(theme::S12)
            .children(items)
    };
    div()
        .flex()
        .flex_row()
        .gap(theme::S24)
        .child(column(left))
        .child(column(right))
}

/// A selector under its label.
pub fn selector(label: &'static str, control: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(theme::S4)
        .child(div().text_role(Role::Body).child(label))
        .child(control)
}

impl MainView {
    pub fn tabs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = texts::t();
        let current = self.model.read(cx).tab;
        let model = self.model.clone();
        let index = Tab::ALL.iter().position(|x| *x == current).unwrap_or(0);
        div().w(theme::TABS_W).child(
            Segmented::new(
                "tabs",
                vec![
                    t.tab_switch.into(),
                    t.tab_board.into(),
                    t.tab_mix.into(),
                    t.tab_output.into(),
                ],
                index,
            )
            .on_select(move |i, _, cx| {
                model.update(cx, |m, cx| {
                    m.tab = Tab::ALL[i];
                    cx.notify();
                });
            }),
        )
    }

    pub fn tab_panel(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let content = match self.model.read(cx).tab {
            Tab::Switch => self.switch_tab(cx),
            Tab::Board => self.board_tab(cx),
            Tab::Mix => self.mix_tab(cx),
            Tab::Output => output_tab::view(self, cx),
        };
        div()
            .id("tab-panel")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.tab_scroll)
            .child(div().px(theme::S20).pb(theme::S16).child(content))
    }

    fn slider_list(&self, list: &[Knob], cx: &mut Context<Self>) -> Vec<AnyElement> {
        list.iter()
            .map(|k| self.slider(*k, cx).into_any_element())
            .collect()
    }

    pub fn slider(&self, knob: Knob, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let m = self.model.read(cx);
        let value = knob
            .get(&m.settings.sound, m.settings.volume)
            .unwrap_or(0.0);
        let accent = theme::stem(&m.stem());
        let modified =
            knob != Knob::Volume && knobs::knob_differs(knob, &m.settings.sound, &m.base());
        let model = self.model.clone();
        let state = self.sliders.iter().find(|(k, _)| *k == knob);
        div().when_some(state, |d, (_, state)| {
            d.child(
                ParamSlider::new(
                    knob as usize,
                    knob.label(),
                    knob.format(value),
                    state,
                    accent,
                )
                .modified(modified)
                .on_reset(texts::t().reset_hint, move |_, cx| {
                    model.update(cx, |m, cx| m.reset_knob(knob, cx));
                }),
            )
        })
    }

    fn mix_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = texts::t();
        let m = self.model.read(cx);
        // Only recordings have a soft lead-in to skip.
        let recording = !matches!(m.settings.sound.source, Source::Synth(_));
        let tight = m.settings.sound.mix.tight;
        let accent = theme::stem(&m.stem());
        let model = self.model.clone();
        let instant = recording.then(|| {
            FieldRow::new(
                t.tight,
                Switch::new("tight", tight, accent).on_change(move |on, _, cx| {
                    model.update(cx, |m, cx| m.edit_sound(|s| s.mix.tight = on, cx));
                }),
            )
            .hint(t.tight_hint)
        });
        div()
            .flex()
            .flex_col()
            .gap(theme::S12)
            .children(instant)
            .child(columns(self.slider_list(&knobs::MIX, cx)))
            .into_any_element()
    }

    /// The synth settings, or why there are none.
    fn timbre(&self, cx: &App) -> Result<Timbre, &'static str> {
        match &self.model.read(cx).settings.sound.source {
            Source::Synth(t) => Ok(*t),
            Source::Recorded(_) => Err(texts::t().fixed_recording),
            Source::Pack(_) => Err(texts::t().fixed_pack),
        }
    }

    fn switch_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = texts::t();
        let timbre = match self.timbre(cx) {
            Ok(x) => x,
            Err(why) => return reason(why),
        };
        let model = self.model.clone();
        let index = SwitchKind::ALL.iter().position(|k| *k == timbre.kind);
        let kinds = Segmented::new(
            "kind",
            SwitchKind::ALL.map(|k| kind_name(k).into()).to_vec(),
            index.unwrap_or(0),
        )
        .on_select(move |i, _, cx| {
            model.update(cx, |m, cx| {
                m.edit_sound(
                    |s| {
                        if let Source::Synth(x) = &mut s.source {
                            x.kind = SwitchKind::ALL[i];
                        }
                    },
                    cx,
                );
            });
        });
        // A linear switch has nothing that clicks, so those sliders would do nothing.
        let silent = timbre.kind == SwitchKind::Linear;
        let list: Vec<Knob> = knobs::SWITCH
            .into_iter()
            .filter(|k| !(silent && matches!(k, Knob::Click | Knob::ClickTone)))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(theme::S12)
            .child(selector(t.kind, kinds))
            .child(columns(self.slider_list(&list, cx)))
            .into_any_element()
    }

    fn board_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = texts::t();
        let timbre = match self.timbre(cx) {
            Ok(x) => x,
            Err(why) => return reason(why),
        };
        let model = self.model.clone();
        let plates = Segmented::new(
            "plate",
            PlateMaterial::ALL.map(|p| plate_name(p).into()).to_vec(),
            PlateMaterial::ALL
                .iter()
                .position(|p| *p == timbre.plate)
                .unwrap_or(0),
        )
        .on_select(move |i, _, cx| {
            model.update(cx, |m, cx| {
                m.edit_sound(
                    |s| {
                        if let Source::Synth(x) = &mut s.source {
                            x.plate = PlateMaterial::ALL[i];
                        }
                    },
                    cx,
                );
            });
        });
        let model = self.model.clone();
        let caps = Segmented::new(
            "caps",
            CapMaterial::ALL.map(|c| cap_name(c).into()).to_vec(),
            CapMaterial::ALL
                .iter()
                .position(|c| *c == timbre.caps)
                .unwrap_or(0),
        )
        .on_select(move |i, _, cx| {
            model.update(cx, |m, cx| {
                m.edit_sound(
                    |s| {
                        if let Source::Synth(x) = &mut s.source {
                            x.caps = CapMaterial::ALL[i];
                        }
                    },
                    cx,
                );
            });
        });
        div()
            .flex()
            .flex_col()
            .gap(theme::S12)
            .child(selector(t.plate, plates))
            .child(selector(t.caps, caps))
            .child(columns(self.slider_list(&knobs::BOARD, cx)))
            .into_any_element()
    }
}

fn reason(text: &'static str) -> AnyElement {
    div()
        .py(theme::S8)
        .text_role(Role::Body)
        .text_color(theme::text_muted())
        .child(text)
        .into_any_element()
}

fn kind_name(k: SwitchKind) -> &'static str {
    let t = texts::t();
    match k {
        SwitchKind::Linear => t.kind_linear,
        SwitchKind::Tactile => t.kind_tactile,
        SwitchKind::Clicky => t.kind_clicky,
        SwitchKind::Buckling => t.kind_buckling,
        SwitchKind::Dome => t.kind_dome,
    }
}

fn plate_name(p: PlateMaterial) -> &'static str {
    let t = texts::t();
    match p {
        PlateMaterial::Polycarbonate => t.plate_pc,
        PlateMaterial::Pom => t.plate_pom,
        PlateMaterial::Fr4 => t.plate_fr4,
        PlateMaterial::Aluminium => t.plate_alu,
        PlateMaterial::Brass => t.plate_brass,
    }
}

fn cap_name(c: CapMaterial) -> &'static str {
    let t = texts::t();
    match c {
        CapMaterial::Abs => t.caps_abs,
        CapMaterial::Pbt => t.caps_pbt,
        CapMaterial::Ceramic => t.caps_ceramic,
    }
}
