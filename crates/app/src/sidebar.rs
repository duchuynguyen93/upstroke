//! Left column: the sound list and the pack import button.

use gpui_kit::prelude::*;
use gpui_kit::*;
use upstroke_ui::theme::{self, Role, StyledExt};
use upstroke_ui::{Button, IconButton, stem_glyph};

use crate::catalog::{self, Entry};
use crate::dialogs::DialogState;
use crate::settings::Selection;
use crate::texts;
use crate::view::MainView;

impl MainView {
    pub fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = texts::t();
        let settings = &self.model.read(cx).settings;
        let selected = settings.selected.clone();
        let groups = [
            (t.group_recorded, catalog::recorded()),
            (t.group_synth, catalog::synthesised()),
            (t.group_custom, catalog::custom(settings)),
            (t.group_packs, catalog::packs(settings)),
        ];

        let mut list = Vec::new();
        let mut n = 0;
        for (title, entries) in groups {
            if entries.is_empty() {
                continue;
            }
            list.push(
                div()
                    .px(theme::S12)
                    .pt(theme::S12)
                    .pb(theme::S4)
                    .text_role(Role::Section)
                    .child(title)
                    .into_any_element(),
            );
            for entry in entries {
                let is_selected = entry.selection == selected;
                list.push(self.row(n, entry, is_selected, cx).into_any_element());
                n += 1;
            }
        }

        let weak = cx.weak_entity();
        div()
            .w(px(theme::SIDEBAR_W))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(theme::frame())
            .border_r_1()
            .border_color(theme::line())
            // Room for the traffic lights; elsewhere only a margin.
            .child(
                div()
                    .h(if cfg!(target_os = "macos") {
                        theme::HEADER_H
                    } else {
                        theme::S8
                    })
                    .flex_none()
                    .flex()
                    .child(self.drag_area("drag-sidebar", cx)),
            )
            .child(
                div()
                    .id("sounds")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.list_scroll)
                    .px(theme::S8)
                    .pb(theme::S8)
                    .flex()
                    .flex_col()
                    .children(list),
            )
            .child(
                div()
                    .flex_none()
                    .p(theme::S12)
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_color(theme::line())
                    .child(
                        Button::new("import", t.import_pack)
                            .icon("folder-plus")
                            .on_click(move |_, _, cx| {
                                if weak.update(cx, |this, cx| this.pick_pack(cx)).is_err() {
                                    log::debug!("the view is gone");
                                }
                            }),
                    ),
            )
    }

    /// Bring the selected row into view (the list is longer than the window).
    pub fn show_selected(&self, cx: &App) {
        let settings = &self.model.read(cx).settings;
        let groups = [
            catalog::recorded(),
            catalog::synthesised(),
            catalog::custom(settings),
            catalog::packs(settings),
        ];
        // The list holds a heading before each non-empty group.
        let mut ix = 0;
        for entries in groups.iter().filter(|g| !g.is_empty()) {
            ix += 1;
            for entry in entries {
                if entry.selection == settings.selected {
                    self.list_scroll.scroll_to_item(ix);
                    return;
                }
                ix += 1;
            }
        }
    }

    fn row(
        &self,
        n: usize,
        entry: Entry,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let t = texts::t();
        let accent = theme::stem(&entry.stem);
        let model = self.model.clone();
        let selection = entry.selection.clone();
        let custom = match entry.selection {
            Selection::Custom(id) if selected => Some(id),
            _ => None,
        };
        let weak = cx.weak_entity();
        div()
            .id(("sound", n))
            .relative()
            .flex_none()
            .min_h(if entry.desc.is_some() {
                theme::ROW_H
            } else {
                theme::H32
            })
            .pl(theme::S12)
            .pr(theme::S6)
            .flex()
            .flex_row()
            .items_center()
            .gap(theme::S8)
            .rounded(theme::R6)
            .cursor_pointer()
            .tab_index(0)
            .when(selected, |d| d.bg(theme::selected()))
            .when(!selected, |d| d.hover(|s| s.bg(theme::hover())))
            .on_click(move |_, _, cx| {
                let selection = selection.clone();
                model.update(cx, |m, cx| m.select(selection, true, cx));
            })
            .when(selected, |d| {
                d.child(
                    div()
                        .absolute()
                        .left_0()
                        .top(theme::S6)
                        .bottom(theme::S6)
                        .w(theme::ROW_MARK_W)
                        .rounded(theme::R_FULL)
                        .bg(accent),
                )
            })
            .child(stem_glyph(theme::stem_on_housing(&entry.stem)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_role(Role::Body)
                            .truncate()
                            .when(selected, |d| d.font_weight(FontWeight::SEMIBOLD))
                            .child(SharedString::from(entry.name.clone())),
                    )
                    .when_some(entry.desc, |d, desc| {
                        d.child(div().text_role(Role::Caption).truncate().child(desc))
                    }),
            )
            .when_some(custom, |d, id| {
                let name = entry.name.clone();
                let weak_delete = weak.clone();
                let rename_name = name.clone();
                d.child(IconButton::new("rename", "pencil", t.rename).on_click(
                    move |_, window, cx| {
                        cx.stop_propagation();
                        let dialog = DialogState::Rename(id);
                        let name = rename_name.clone();
                        if weak
                            .update(cx, |this, cx| this.open_dialog(dialog, &name, window, cx))
                            .is_err()
                        {
                            log::debug!("the view is gone");
                        }
                    },
                ))
                .child(IconButton::new("delete", "trash-2", t.delete).on_click(
                    move |_, window, cx| {
                        cx.stop_propagation();
                        let dialog = DialogState::Delete(id, name.clone());
                        if weak_delete
                            .update(cx, |this, cx| this.open_dialog(dialog, "", window, cx))
                            .is_err()
                        {
                            log::debug!("the view is gone");
                        }
                    },
                ))
            })
    }

    fn pick_pack(&mut self, cx: &mut Context<Self>) {
        if self.model.read(cx).demo {
            return;
        }
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(texts::t().import_prompt.into()),
        });
        let model = self.model.clone();
        cx.spawn(async move |_, cx| {
            if let Ok(Ok(Some(paths))) = picked.await
                && let Some(dir) = paths.into_iter().next()
            {
                model.update(cx, |m, cx| m.import_pack(dir, cx));
            }
        })
        .detach();
    }
}
