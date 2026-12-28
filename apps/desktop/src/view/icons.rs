//! Monochrome 24-unit line icons, rendered by GPUI at the window's scale.
use gpui_kit::{prelude::*, *};
use std::path::Path;

macro_rules! icon {
    ($path:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="black" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" d=""#,
            $path,
            r#""/></svg>"#
        )
    };
}

pub(super) const SUN: &str = icon!(
    "M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0 M12 2v2 M12 20v2 M2 12h2 M20 12h2 M5 5l1.5 1.5 M17.5 17.5 19 19 M19 5l-1.5 1.5 M6.5 17.5 5 19"
);
pub(super) const MOON: &str = icon!("M21 14A9 9 0 0 1 10 3a9 9 0 1 0 11 11Z");
pub(super) const TRAY: &str = icon!("M3 15v4q0 2 2 2h14q2 0 2-2v-4 M12 3v12 M7 10l5 5 5-5");
pub(super) const CLOSE: &str = icon!("M6 6l12 12 M18 6 6 18");
pub(super) const COMPACT: &str =
    icon!("M4 4h16q2 0 2 2v12q0 2-2 2H4q-2 0-2-2V6q0-2 2-2Z M11 11h8v6h-8Z");
pub(super) const EXPAND: &str = icon!("M4 10V4h6M14 4h6v6M20 14v6h-6M10 20H4v-6");
pub(super) const ARROW: &str = icon!("M4 12h16 M14 6l6 6-6 6");
pub(super) const MONITOR: &str =
    icon!("M4 4h16q2 0 2 2v9q0 2-2 2H4q-2 0-2-2V6q0-2 2-2Z M12 17v4 M8 21h8");
pub(super) const PRINT: &str = icon!(
    "M3 10a9 9 0 0 1 18 0 M3 14v1 M6 18c2-4-1-8 2-11a6 6 0 0 1 10 4q0 5 2 6 M9 21c3-5-1-10 2-11a2 2 0 0 1 3 2q0 6 2 8 M12 17l-1 5"
);

pub(super) fn file(path: &Path) -> &'static str {
    let suffix = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    match suffix.to_ascii_lowercase().as_str() {
        "mp4" | "mkv" | "mov" | "webm" | "avi" => {
            icon!("M4 4h16q2 0 2 2v12q0 2-2 2H4q-2 0-2-2V6q0-2 2-2Z M10 8l6 4-6 4Z")
        }
        "mp3" | "wav" | "flac" | "m4a" | "ogg" => {
            icon!("M3 10v4 M8 5v14 M12 2v20 M16 8v8 M21 6v12")
        }
        "png" | "jpg" | "jpeg" | "webp" | "avif" | "gif" | "heic" => icon!(
            "M5 3h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2V5q0-2 2-2Z M3 18l5-5 3 3 5-6 5 6 M10 8a1.5 1.5 0 1 1-3 0 1.5 1.5 0 1 1 3 0"
        ),
        "zip" | "7z" | "tar" | "gz" | "rar" => icon!("M3 4h18v5H3Z M5 9v11h14V9 M10 13h4"),
        _ => icon!("M5 2h9l5 5v15H5Z M14 2v5h5 M9 12h6 M9 16h4"),
    }
}

pub(super) fn symbol(data: &'static str, side: f32, color: Hsla) -> impl IntoElement {
    svg()
        .data(data.as_bytes())
        .size(px(side))
        .flex_shrink_0()
        .text_color(color)
}
