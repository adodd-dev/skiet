#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod device;
mod selection;
#[cfg(test)]
mod tests;
mod view;

use gpui_kit::{prelude::*, *};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use component::input::{InputEvent, InputState};
use device::Device;
use selection::Selection;

fn main() {
    gpui_kit::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx| {
            gpui_kit::init(cx);
            // Only the wordmark uses this face. The system font remains the fallback.
            let _ = cx
                .text_system()
                .add_fonts(vec![std::borrow::Cow::Borrowed(include_bytes!(
                    "../assets/geist-pixel-square.ttf"
                ))]);
            let bounds = Bounds::centered(None, default_size(), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(compact_size()),
                titlebar: Some(TitlebarOptions {
                    title: Some("Skiet".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let opening = gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| {
                    let mut desktop = Desktop::new(window, cx);
                    desktop.load_device(window, cx);
                    desktop
                })
            });
            cx.spawn(async move |cx| {
                if let Err(error) = opening.await {
                    // A native dialog can dispatch more events. Leave the app free to handle them.
                    report_startup_error(&format!("Could not open the Skiet window.\n\n{error}"));
                    cx.update(|cx| cx.quit());
                } else {
                    cx.update(|cx| cx.activate(true));
                }
            })
            .detach();
        });
}

#[cfg(windows)]
fn report_startup_error(message: &str) {
    use windows::{
        Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW},
        core::{HSTRING, w},
    };

    // There is no console or GPUI window to display the error.
    // SAFETY: both strings are null-terminated and live until the dialog closes.
    let text = HSTRING::from(message);
    unsafe {
        MessageBoxW(None, &text, w!("Skiet"), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
fn report_startup_error(message: &str) {
    eprintln!("{message}");
}

enum Page {
    Loading,
    Problem(device::Error),
    Setup(Device),
    Files(Option<Device>),
}

fn default_size() -> Size<Pixels> {
    size(px(780.), px(550.))
}

fn compact_size() -> Size<Pixels> {
    size(px(480.), px(224.))
}

#[derive(Default)]
struct Checks {
    total: usize,
    done: usize,
    queued: Vec<PathBuf>,
}

impl Checks {
    fn is_active(&self) -> bool {
        self.total > 0
    }
}

struct Desktop {
    page: Page,
    name: Entity<InputState>,
    saving: bool,
    save_error: Option<device::Error>,
    selection: Selection,
    checks: Checks,
    full_size: Option<Size<Pixels>>,
    picking: bool,
    picker_error: bool,
    dark: Option<bool>,
    skipped: bool,
    reviewed_skips: usize,
    cursor: usize,
    scroll: UniformListScrollHandle,
    list_focus: FocusHandle,
    choose_focus: FocusHandle,
}

impl Desktop {
    fn is_compact(&self, window: &Window) -> bool {
        matches!(self.page, Page::Files(_)) && window.viewport_size().height < px(340.)
    }

    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let choose_focus = cx.focus_handle().tab_stop(true);
        window.focus(&choose_focus, cx);
        let mut last_size = window.viewport_size();
        cx.observe_window_bounds(window, move |this, window, cx| {
            let size = window.viewport_size();
            if size == last_size {
                return;
            }
            last_size = size;
            // A manual resize can hide the focused list or navigation button.
            if this.is_compact(window) {
                window.focus(&this.choose_focus, cx);
            } else if this.list_focus.is_focused(window) && this.count() > 0 {
                this.scroll
                    .scroll_to_item(this.cursor, ScrollStrategy::Nearest);
            }
        })
        .detach();
        cx.observe_window_appearance(window, |this, window, cx| {
            if this.dark.is_none() {
                component::Theme::sync_system_appearance(Some(window), cx);
                cx.notify();
            }
        })
        .detach();
        let name = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(
            &name,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => this.save_device(window, cx),
                InputEvent::Focus | InputEvent::Blur => cx.notify(),
                InputEvent::Change => {
                    if this.save_error == Some(device::Error::Name) {
                        this.save_error = None;
                    }
                    cx.notify();
                }
            },
        )
        .detach();
        Self {
            page: Page::Files(None),
            name,
            saving: false,
            save_error: None,
            selection: Selection::default(),
            checks: Checks::default(),
            full_size: None,
            picking: false,
            picker_error: false,
            dark: None,
            skipped: false,
            reviewed_skips: 0,
            cursor: 0,
            scroll: UniformListScrollHandle::new(),
            list_focus: cx.focus_handle().tab_stop(true),
            choose_focus,
        }
    }

    fn choose(&mut self, cx: &mut Context<Self>) {
        if self.picking {
            return;
        }
        self.picking = true;
        self.picker_error = false;
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let answer = prompt.await;
            let _ = this.update(cx, |this, cx| {
                this.picking = false;
                match answer {
                    Ok(Ok(Some(paths))) => this.enqueue(paths, cx),
                    Ok(Ok(None)) => {}
                    _ => this.picker_error = true,
                }
                cx.notify();
            });
        })
        .detach();
    }

    // One batch at a time keeps drops in order, even on a slow drive.
    fn enqueue(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        self.picker_error = false;
        let busy = self.checks.is_active();
        self.checks.total += paths.len();
        cx.notify();
        if busy {
            self.checks.queued.extend(paths);
            return;
        }
        // Keep earlier failures until the user has opened their list.
        self.selection.skipped.drain(..self.reviewed_skips);
        self.reviewed_skips = 0;
        if self.skipped {
            self.show_list(false);
        }
        self.check_batch(paths, cx);
    }

    fn check_batch(&self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        // A slow drive can stall between any two files. Count each result,
        // but refresh the window at most twenty times a second.
        let done = Arc::new(AtomicUsize::new(self.checks.done));
        let progress = done.clone();
        let updates = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let count = progress.load(Ordering::Relaxed);
                if this
                    .update(cx, |this, cx| {
                        if this.checks.done != count {
                            this.checks.done = count;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
        });
        let task = cx.background_spawn(async move {
            selection::inspect(paths, || {
                done.fetch_add(1, Ordering::Relaxed);
            })
        });
        cx.spawn(async move |this, cx| {
            let files = task.await;
            drop(updates);
            let _ = this.update(cx, |this, cx| {
                this.checks.done = this.checks.total - this.checks.queued.len();
                this.selection.add(files);
                if this.checks.queued.is_empty() {
                    this.checks = Checks::default();
                    if this.selection.files.is_empty() {
                        this.show_list(true);
                    }
                } else {
                    let queued = std::mem::take(&mut this.checks.queued);
                    this.check_batch(queued, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn show_list(&mut self, skipped: bool) {
        self.skipped = skipped;
        self.cursor = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    fn count(&self) -> usize {
        if self.skipped {
            self.selection.skipped.len()
        } else {
            self.selection.files.len()
        }
    }

    fn remove(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.selection.remove(index);
        self.cursor = index.min(self.count().saturating_sub(1));
        if self.count() == 0 {
            window.focus(&self.choose_focus, cx);
        } else {
            window.focus(&self.list_focus, cx);
            self.scroll
                .scroll_to_item(self.cursor, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn navigate(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.count().saturating_sub(1);
        match event.keystroke.key.as_str() {
            "up" => self.cursor = self.cursor.saturating_sub(1),
            "down" => self.cursor = (self.cursor + 1).min(last),
            "home" => self.cursor = 0,
            "end" => self.cursor = last,
            "delete" | "backspace" if !self.skipped && self.cursor < self.count() => {
                self.remove(self.cursor, window, cx);
                return;
            }
            _ => return,
        }
        self.scroll
            .scroll_to_item(self.cursor, ScrollStrategy::Nearest);
        cx.notify();
    }
}
