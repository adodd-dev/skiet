use gpui_kit::{
    base::Disableable,
    component::{Theme, ThemeMode, button::*, scroll::ScrollableElement as _, tooltip::Tooltip},
    prelude::*,
    *,
};

use crate::{Desktop, Page, compact_size, selection::size_label};
use std::path::MAIN_SEPARATOR;

mod icons;
mod setup;

use icons::symbol;

#[derive(Clone, Copy)]
struct Palette {
    paper: Hsla,
    ink: Hsla,
    muted: Hsla,
    line: Hsla,
    subtle: Hsla,
    accent: Hsla,
}

impl Palette {
    fn new(dark: bool) -> Self {
        let tone = |light, night| Hsla::from(rgb(if dark { night } else { light }));
        Self {
            paper: tone(0xffffff, 0x171b23),
            ink: tone(0x141820, 0xf5f7fa),
            muted: tone(0x465161, 0xc1c9d5),
            line: tone(0xdfe3e9, 0x343c4a),
            subtle: tone(0xf5f6f8, 0x202631),
            accent: tone(0x5145bc, 0xb4abff),
        }
    }
}

fn header_button(id: &'static str, cx: &Context<Desktop>) -> Button {
    let foreground = Hsla::from(rgb(0xe2e7ef));
    let style = ButtonCustomVariant::new(cx)
        .color(rgb(0x131720).into())
        .foreground(foreground)
        .hover(rgb(0x303847).into())
        .hover_foreground(rgb(0xffffff).into())
        .active(rgb(0x3d4757).into())
        .shadow(false);
    Button::new(id)
        .custom(style)
        .text_color(foreground)
        .rounded(px(7.))
        .tab_stop(true)
}

fn current_section(title: &'static str) -> impl IntoElement {
    div()
        .id("section")
        .role(Role::Label)
        .aria_value(format!("{title}, current section"))
        .flex()
        .items_center()
        .px_3()
        .h(px(32.))
        .rounded(px(7.))
        .bg(rgb(0x303847))
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .child(title)
}

fn heading(text: &'static str) -> impl IntoElement {
    div()
        .id("title")
        .test_support()
        .role(Role::Heading)
        .aria_level(1)
        .aria_label(text)
        .text_size(px(29.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

// Only shorten the visual label. Keep the original for hover and assistive tools.
fn folder_label(folder: String) -> String {
    // Network paths need their server and share. Let the row elide the middle.
    if !folder.starts_with(r"\\") && folder.chars().count() > 48 {
        let mut parts = folder.rsplitn(3, MAIN_SEPARATOR);
        if let (Some(leaf), Some(parent), Some(prefix)) = (parts.next(), parts.next(), parts.next())
            && let Some((root, _)) = prefix.split_once(MAIN_SEPARATOR)
            && !parent.is_empty()
        {
            return [root, "…", parent, leaf].join(std::path::MAIN_SEPARATOR_STR);
        }
    }
    folder
}

impl Desktop {
    fn primary(
        id: &'static str,
        label: &'static str,
        colors: Palette,
        cx: &Context<Self>,
    ) -> Button {
        let style = ButtonCustomVariant::new(cx)
            .color(colors.ink)
            .foreground(colors.paper)
            .hover(colors.muted)
            .active(colors.ink)
            .shadow(false);
        Button::new(id)
            .label(label)
            .custom(style)
            .bg(colors.ink)
            .rounded(px(8.))
            .h(px(40.))
            .px_4()
            .tab_stop(true)
    }

    fn choose_button(&self, colors: Palette, cx: &Context<Self>) -> Button {
        let empty = self.selection.files.is_empty() && !self.checks.is_active();
        let label = if empty { "Choose files" } else { "Add files" };
        let shortcut = if cx.platform_info().is_mac() {
            "Cmd+O"
        } else {
            "Ctrl+O"
        };
        Self::primary("choose", label, colors, cx)
            .tooltip(format!("{label} ({shortcut})"))
            .when(empty, |button| {
                button.child(
                    div()
                        .id("shortcut")
                        .role(Role::Label)
                        .test_support()
                        .aria_value(shortcut)
                        .ml_1()
                        .text_size(px(12.))
                        .text_color(colors.paper)
                        .border_1()
                        .border_color(colors.paper.opacity(0.4))
                        .rounded(px(4.))
                        .px_1()
                        .child(shortcut),
                )
            })
            .track_focus(&self.choose_focus)
            .on_click(cx.listener(|this, _, _, cx| this.choose(cx)))
    }

    fn row(
        &self,
        index: usize,
        colors: Palette,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let (path, detail) = if self.skipped {
            let (path, reason) = &self.selection.skipped[index];
            (path, reason.to_string())
        } else {
            let file = &self.selection.files[index];
            (&file.path, size_label(file.bytes.into()))
        };
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned();
        let parent = path
            .parent()
            .map(|dir| dir.display().to_string())
            .unwrap_or_default();
        let focused = self.list_focus.is_focused(window) && self.cursor == index;
        let label = format!("{name}, {detail}, {parent}");
        let location = path.display().to_string();
        div()
            .id(("file", index))
            .role(Role::ListBoxOption)
            .aria_label(label)
            .tooltip(move |window, cx| Tooltip::new(location.clone()).build(window, cx))
            .aria_position_in_set(index + 1)
            .aria_size_of_set(self.count())
            .aria_selected(focused)
            .flex()
            .items_center()
            .gap_3()
            .h(if window.viewport_size().height < px(420.) {
                px(51.)
            } else {
                px(60.)
            })
            .w_full()
            .px_2()
            .border_b_1()
            .border_color(colors.line)
            .hover(move |style| style.bg(colors.subtle))
            .when(focused, |row| {
                row.bg(colors.subtle)
                    .border_l_2()
                    .border_color(colors.ink)
                    .aria_active_descendant()
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.cursor = index;
                    window.focus(&this.list_focus, cx);
                    cx.notify();
                }),
            )
            .child(symbol(icons::file(path), 22., colors.muted))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .truncate()
                            .text_ellipsis_middle()
                            .font_weight(FontWeight::MEDIUM)
                            .child(name.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .map(|label| {
                                if parent.starts_with(r"\\") {
                                    label.text_ellipsis_middle()
                                } else {
                                    label.text_ellipsis_start()
                                }
                            })
                            .text_color(colors.muted)
                            .text_size(px(13.))
                            .child(if focused {
                                parent
                            } else {
                                folder_label(parent)
                            }),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(14.))
                    .text_color(colors.muted)
                    .child(detail),
            )
            .when(!self.skipped, |row| {
                row.child(
                    Button::new(SharedString::from(format!("remove-{index}")))
                        .ghost()
                        .size(px(32.))
                        .p_0()
                        .tooltip("Remove from list")
                        .child(symbol(icons::CLOSE, 17., colors.muted))
                        .accessibility_label(format!("Remove {name} from the list"))
                        .tab_stop(false)
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.remove(index, window, cx)),
                        ),
                )
            })
    }

    fn list(&self, colors: Palette, cx: &Context<Self>) -> impl IntoElement {
        let title = if self.skipped {
            "Skipped files"
        } else {
            "Selected files"
        };
        div().flex().flex_col().flex_1().min_h_0().gap_4().px_6().pt_5()
            .child(div().flex().items_center().justify_between()
                .child(heading(title)).child(self.choose_button(colors, cx)))
            .child(div().id("files").flex_1().min_h_0().border_t_1().border_color(colors.line)
                .track_focus(&self.list_focus).role(Role::ListBox).aria_label(title)
                .aria_description(if self.skipped {
                    "Use the arrow keys to review why files were skipped."
                } else {
                    "Use the arrow keys to review files. Delete removes a selected file from the list."
                })
                .on_key_down(cx.listener(Self::navigate))
                .child(uniform_list("rows", self.count(), cx.processor(move |this, range: std::ops::Range<usize>, window, cx| {
                    range.map(|i| this.row(i, colors, window, cx).into_any_element()).collect::<Vec<_>>()
                })).size_full().track_scroll(&self.scroll))
                .vertical_scrollbar(&self.scroll))
    }

    fn resize_files(&mut self, expand: bool, window: &mut Window, cx: &mut Context<Self>) {
        if expand {
            window.resize(self.full_size.take().unwrap_or_else(crate::default_size));
        } else {
            self.full_size = Some(window.viewport_size());
            window.resize(compact_size());
        }
        window.focus(
            if expand && self.count() > 0 {
                &self.list_focus
            } else {
                &self.choose_focus
            },
            cx,
        );
        cx.notify();
    }

    fn file_overview(&self, colors: Palette, cx: &Context<Self>) -> impl IntoElement {
        let count = self.selection.files.len();
        let title = if self.checks.is_active() {
            "Checking files"
        } else if count > 0 {
            "Selected files"
        } else if !self.selection.skipped.is_empty() {
            "No files added"
        } else {
            "Drop files here"
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .justify_center()
            .px_6()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("compact-title")
                            .role(Role::Heading)
                            .aria_level(1)
                            .aria_label(title)
                            .text_size(px(21.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(self.choose_button(colors, cx)),
            )
            .when(!self.checks.is_active() && !self.picker_error, |panel| {
                let detail = if let Some(file) = self.selection.files.first() {
                    file.path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                } else if self.selection.skipped.is_empty() {
                    "Files stay on this computer.".to_owned()
                } else {
                    "Review skipped files to see why.".to_owned()
                };
                let extra = (count > 1).then(|| format!("and {} more", count - 1));
                let accessible = match &extra {
                    Some(more) => format!("{detail} {more}"),
                    None => detail.clone(),
                };
                panel.child(
                    div()
                        .id("file-detail")
                        .test_support()
                        .role(Role::Label)
                        .aria_value(accessible)
                        .text_color(colors.muted)
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_ellipsis_middle()
                                .child(detail),
                        )
                        .when_some(extra, |line, more| {
                            line.child(div().flex_shrink_0().child(more))
                        }),
                )
            })
    }

    fn check_progress(&self, colors: Palette) -> impl IntoElement {
        let done = self.checks.done;
        let total = self.checks.total;
        let label = format!("{done} of {total} checked");
        let percent = done * 100 / total;
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .px_6()
            .py(if self.picker_error { px(2.) } else { px(8.) })
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("check-count")
                            .test_support()
                            .role(Role::Label)
                            .aria_value(label.clone())
                            .child(label),
                    )
                    .child(format!("{percent}%")),
            )
            .child(
                base::Progress::new("check-progress")
                    .value(percent as f32)
                    .accessibility_label("Checking files")
                    .w_full()
                    .h(px(12.))
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                let step = bounds.size.width / 100.;
                                let tick = size(step - px(1.), bounds.size.height);
                                for i in 0..100 {
                                    let origin = bounds.origin + point(step * i as f32, px(0.));
                                    let color = if i < percent {
                                        colors.accent
                                    } else {
                                        colors.line
                                    };
                                    window.paint_quad(fill(Bounds::new(origin, tick), color));
                                }
                            },
                        )
                        .size_full(),
                    ),
            )
    }

    fn footer(&self, compact: bool, colors: Palette, cx: &Context<Self>) -> impl IntoElement {
        let count = self.selection.files.len();
        let summary = match count {
            0 if self.checks.is_active() => "Files stay on this computer.".to_owned(),
            0 => "No files selected".to_owned(),
            1 => format!("1 file, {}", size_label(self.selection.total())),
            _ => format!("{count} files, {}", size_label(self.selection.total())),
        };
        let skipped = self.selection.skipped.len();
        let action = if self.skipped && !compact {
            "Back to selection".to_string()
        } else {
            format!("Review {skipped} skipped")
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(56.))
            .flex_shrink_0()
            .px_6()
            .bg(colors.subtle)
            .border_t_1()
            .border_color(colors.line)
            .child(
                div()
                    .id("summary")
                    .role(Role::Status)
                    .test_support()
                    .aria_label(summary.clone())
                    .font_weight(FontWeight::MEDIUM)
                    .child(summary),
            )
            .when(skipped == 0, |bar| {
                if let Page::Files(Some(device)) = &self.page {
                    let name = device.display_name();
                    bar.child(
                        div()
                            .ml_4()
                            .min_w_0()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(symbol(icons::MONITOR, 17., colors.muted))
                            .child(
                                div()
                                    .id("local-name")
                                    .role(Role::Label)
                                    .aria_value(format!("This computer: {name}"))
                                    .test_support()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(14.))
                                    .text_color(colors.muted)
                                    .child(name),
                            ),
                    )
                } else {
                    bar
                }
            })
            .when(skipped > 0, |bar| {
                bar.child(
                    Button::new("skipped")
                        .ghost()
                        .label(action)
                        .tab_stop(true)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.reviewed_skips = this.selection.skipped.len();
                            if compact {
                                this.show_list(true);
                                this.resize_files(true, window, cx);
                                return;
                            }
                            this.show_list(!this.skipped);
                            window.focus(
                                if this.count() == 0 {
                                    &this.choose_focus
                                } else {
                                    &this.list_focus
                                },
                                cx,
                            );
                            cx.notify();
                        })),
                )
            })
    }
}

impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let system_dark = ThemeMode::from(window.appearance()).is_dark();
        let dark = self.dark.unwrap_or(system_dark);
        let colors = Palette::new(dark);
        let mode = if dark { "Light mode" } else { "Dark mode" };
        let compact = self.is_compact(window);
        let mut header = div()
            .flex()
            .items_center()
            .gap_3()
            .h(if compact { px(48.) } else { px(60.) })
            .flex_shrink_0()
            .px_6()
            .bg(rgb(0x131720))
            .text_color(rgb(0xf5f7fa))
            .child(
                div()
                    .id("wordmark")
                    .role(Role::Label)
                    .aria_value("Skiet")
                    .test_support()
                    .font_family("Geist Pixel Square")
                    .text_size(px(26.))
                    .child("Skiet"),
            );

        let nav = div().flex().gap_2().items_center();
        match &self.page {
            Page::Files(device) if !compact => {
                let label = if device.is_some() {
                    "This computer"
                } else {
                    "Retry setup"
                };
                let settings = header_button("device", cx)
                    .label(label)
                    .on_click(cx.listener(|this, _, window, cx| match &this.page {
                        Page::Files(Some(device)) => this.edit_device(device.clone(), window, cx),
                        Page::Files(None) => this.load_device(window, cx),
                        _ => {}
                    }));
                header = header.child(nav.child(current_section("Files")).child(settings));
            }
            Page::Setup(device) if device.name.is_some() => {
                header = header.child(
                    nav.child(
                        header_button("back", cx)
                            .label("Files")
                            .disabled(self.saving)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.cancel_edit(window, cx)),
                            ),
                    )
                    .child(current_section("This computer")),
                );
            }
            _ => {}
        }
        let mut header = header.child(div().flex_1());
        if matches!(self.page, Page::Files(_)) && !window.is_maximized() && !window.is_fullscreen()
        {
            let (label, icon) = if compact {
                ("Expand window", icons::EXPAND)
            } else {
                ("Compact view", icons::COMPACT)
            };
            header = header.child(
                header_button("compact", cx)
                    .accessibility_label(label)
                    .tooltip(if compact {
                        "Expand window (Esc)"
                    } else {
                        label
                    })
                    .size(px(36.))
                    .p_0()
                    .child(symbol(icon, 20., rgb(0xf5f7fa).into()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.resize_files(compact, window, cx);
                    })),
            );
        }
        let header = header.child(
            header_button("theme", cx)
                .accessibility_label(mode)
                .tooltip(mode)
                .size(px(36.))
                .p_0()
                .child(symbol(
                    if dark { icons::SUN } else { icons::MOON },
                    20.,
                    rgb(0xf5f7fa).into(),
                ))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.dark = (dark == system_dark).then_some(!dark);
                    let mode = if dark {
                        ThemeMode::Light
                    } else {
                        ThemeMode::Dark
                    };
                    Theme::change(mode, Some(window), cx);
                    cx.notify();
                })),
        );
        let root = div()
            .id("desktop")
            .flex()
            .flex_col()
            .size_full()
            .bg(colors.paper)
            .text_color(colors.ink)
            .text_size(px(15.))
            .child(header);
        if !matches!(self.page, Page::Files(_)) {
            return root.child(self.setup(colors, window, cx));
        }
        let busy_or_error = self.checks.is_active() || self.picker_error;
        let content = if compact || (self.count() == 0 && busy_or_error) {
            self.file_overview(colors, cx).into_any_element()
        } else if self.count() == 0 {
            let tight_spacing = window.viewport_size().height < px(440.);
            let hint = "Check names and sizes. Files stay on this computer.";
            div()
                .flex()
                .flex_col()
                .flex_1()
                .m(if tight_spacing { px(12.) } else { px(24.) })
                .rounded(px(14.))
                .border_1()
                .border_dashed()
                .border_color(colors.muted.opacity(0.55))
                .items_center()
                .justify_center()
                .gap(if tight_spacing { px(8.) } else { px(14.) })
                .child(symbol(
                    icons::TRAY,
                    if tight_spacing { 28. } else { 40. },
                    colors.ink,
                ))
                .child(heading("Drop files here"))
                .child(
                    div()
                        .text_color(colors.muted)
                        .id("drop-hint")
                        .role(Role::Label)
                        .aria_value(hint)
                        .child(hint),
                )
                .child(self.choose_button(colors, cx))
                .into_any_element()
        } else {
            self.list(colors, cx).into_any_element()
        };
        root.on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
            if ev.keystroke.key == "o" && ev.keystroke.modifiers.secondary(cx) {
                this.choose(cx);
            } else if compact && ev.keystroke.key == "escape" {
                this.resize_files(true, window, cx);
            }
        }))
        .drag_over::<ExternalPaths>(move |s, _, _, _| {
            s.bg(colors.subtle).border_2().border_color(colors.ink)
        })
        .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
            this.enqueue(paths.paths().to_vec(), cx)
        }))
        .child(content)
        .when(self.checks.is_active(), |el| {
            el.child(self.check_progress(colors))
        })
        .when(self.picker_error, |el| {
            let message = "Could not open the file picker. Drop files here instead.";
            el.child(
                div()
                    .id("notice")
                    .role(Role::Status)
                    .aria_label(message)
                    .px_6()
                    .py(if compact { px(3.) } else { px(8.) })
                    .text_color(colors.muted)
                    .child(message),
            )
        })
        .child(self.footer(compact, colors, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::{folder_label, icons};
    use std::path::{MAIN_SEPARATOR_STR, Path};

    #[test]
    fn long_folder_labels_keep_the_two_nearest_folders() {
        let short = ["Projects", "Résumé"].join(MAIN_SEPARATOR_STR);
        assert_eq!(folder_label(short.clone()), short);
        let long = [
            "C:",
            "a long folder name that would crowd the file row",
            &short,
        ]
        .join(MAIN_SEPARATOR_STR);
        assert_eq!(
            folder_label(long),
            ["C:", "…", &short].join(MAIN_SEPARATOR_STR)
        );
    }

    #[test]
    fn network_folders_keep_the_server_and_share() {
        for server in ["office", "home"] {
            let folder = format!(r"\\{server}\team\previous projects and archives\Design\Reports");
            assert_eq!(folder_label(folder.clone()), folder);
        }
    }

    #[test]
    fn file_symbols_ignore_case_and_fall_back_to_a_document() {
        let symbol = |name: &str| icons::file(Path::new(name));
        assert_eq!(symbol("film.MOV"), symbol("film.mp4"));
        assert_eq!(symbol("README"), symbol("file.unknown"));
        let symbols = ["doc.pdf", "film.mp4", "art.png", "mix.wav", "archive.zip"].map(symbol);
        for (index, icon) in symbols.iter().enumerate() {
            assert!(!symbols[..index].contains(icon));
        }
    }
}
