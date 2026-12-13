//! The output size the title runs at, for host copies that may be made
//! smaller than the console's (see `crate::ui_half`).
//!
//! The title sizes its window and back buffers from its own settings; the
//! Resolution option (`LARP_RESOLUTION`, `1920x1080` here) says which size
//! that is. With no such option the window is the default 1920x1080 this
//! fork runs at.

use std::sync::OnceLock;

type Size = (u32, u32);

/// Whether the output is known and fits in `width` x `height`: the size
/// `LARP_RESOLUTION` asks for, else the 1920x1080 default.
pub(crate) fn fits(width: u32, height: u32) -> bool {
    let (w, h) = configured().unwrap_or((1920, 1080));
    w <= width && h <= height
}

fn configured() -> Option<Size> {
    static ONCE: OnceLock<Option<Size>> = OnceLock::new();
    *ONCE.get_or_init(|| std::env::var("LARP_RESOLUTION").ok().and_then(|text| parse(&text)))
}

/// The size a `LARP_RESOLUTION` text names (`1920x1080`, case ignored).
fn parse(text: &str) -> Option<Size> {
    let (w, h) = text.trim().split_once(['x', 'X'])?;
    let w = w.trim().parse().ok()?;
    let h = h.trim().parse().ok()?;
    (w != 0 && h != 0).then_some((w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resolution_text_names_a_size() {
        assert_eq!(parse("1920x1080"), Some((1920, 1080)));
        assert_eq!(parse(" 2560X1440 "), Some((2560, 1440)));
        assert_eq!(parse("1080p"), None);
        assert_eq!(parse("0x1080"), None);
    }
}
