//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";
/// Pictures from the internet.
pub const WEB: &str = "web:";

/// The assistants, by their names.
pub const HELPER: &str = "helper:";
macro_rules! logo {
    ($f:literal) => {
        include_bytes!(concat!("../res/assistants/", $f, ".png"))
    };
}
fn logo(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "Claude" => logo!("claude"),
        "ChatGPT" => logo!("chatgpt"),
        "Gemini" => logo!("gemini"),
        "Copilot" => logo!("copilot"),
        "Perplexity" => logo!("perplexity"),
        "Grok" => logo!("grok"),
        "DeepSeek" => logo!("deepseek"),
        "Mistral" => logo!("mistral"),
        "Notebook" => logo!("notebook"),
        _ => return None,
    })
}

/// Slow; runs on a worker thread.
pub fn load(key: &str) -> Option<Pixels> {
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(u) = key.strip_prefix(WEB) {
        return smooth_platform::web::fetch(u, 4 << 20, |_| {}).ok().and_then(|b| image::decode(&b, 420).ok());
    }
    if let Some(n) = key.strip_prefix(HELPER) {
        return image::decode(logo(n)?, 96).ok();
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    apps::icon(key, SIZE.load(Relaxed)).or_else(|| apps::sender_icon(key))
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_assistant_has_a_picture() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        for h in crate::views::extra::HELPERS {
            assert!(super::load(&format!("{}{}", super::HELPER, h.0)).is_some_and(|p| p.w >= 48), "{}", h.0);
        }
    }
}
