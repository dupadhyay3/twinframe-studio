/// Whether a release such as `v1.2.3` is newer than this version. Test versions
/// such as `v1.2.3-beta` and other names are not offered.
pub fn is_newer(release: &str, current: &str) -> bool {
    match (numbers(release), numbers(current)) {
        (Some(release), Some(current)) => release > current,
        _ => false,
    }
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.strip_prefix('v').unwrap_or(version).split('.');
    let mut next = || parts.next()?.parse().ok();
    let numbers = [next()?, next()?, next()?];
    parts.next().is_none().then_some(numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_only_newer_releases() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("v0.0.9", "0.1.0"));
        assert!(!is_newer("v0.2.0-beta", "0.1.0"));
        assert!(!is_newer("v0.2", "0.1.0"));
        assert!(!is_newer("v0.2.0.1", "0.1.0"));
        assert!(!is_newer("nightly", "0.1.0"));
    }
}
