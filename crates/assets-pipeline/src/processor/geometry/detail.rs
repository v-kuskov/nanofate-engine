//! The detail threshold a node name carries.

use assets::Threshold;

pub(super) fn split(name: &str) -> (&str, Threshold) {
    suffix(name).unwrap_or((name, Threshold::ZERO))
}

fn suffix(name: &str) -> Option<(&str, Threshold)> {
    let (base, digits) = name.rsplit_once('-')?;
    if base.is_empty() || digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let threshold = u8::try_from(digits.parse::<u32>().ok()?).ok()?;
    Threshold::new(threshold).map(|threshold| (base, threshold))
}
