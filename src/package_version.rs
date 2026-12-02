//! Build metadata for checking the packaged sidecar after installation.

pub(super) fn version() -> String {
    render(option_env!("PAW_PACKAGED_ENGINE_SHA256"))
}

fn render(digest: Option<&str>) -> String {
    let base = concat!("meow-paw ", env!("CARGO_PKG_VERSION"));
    match digest.filter(|digest| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    }) {
        Some(digest) => format!("{base}\npackaged-meow-sha256 {digest}"),
        None => base.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_the_build_digest_only_when_canonical() {
        let base = concat!("meow-paw ", env!("CARGO_PKG_VERSION"));
        let digest = "a1".repeat(32);
        assert_eq!(
            render(Some(&digest)),
            format!("{base}\npackaged-meow-sha256 {digest}")
        );
        for invalid in ["", "deadbeef", &"A1".repeat(32), &"g".repeat(64)] {
            assert_eq!(render(Some(invalid)), base);
        }
        assert_eq!(render(None), base);
    }
}
