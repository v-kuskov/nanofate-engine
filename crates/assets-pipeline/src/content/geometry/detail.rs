pub(super) fn detail_name(name: &str) -> (&str, u8) {
    detail_suffix(name).unwrap_or((name, 0))
}

pub(super) fn detail_suffix(name: &str) -> Option<(&str, u8)> {
    let (base, digits) = name.rsplit_once('-')?;
    if base.is_empty() || digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let threshold = u8::try_from(digits.parse::<u32>().ok()?).ok()?;
    (threshold <= 100).then_some((base, threshold))
}
