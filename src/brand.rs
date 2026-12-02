//! Desktop icon assets and the original Paw mark for the window chrome and trays.
use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;

// A Paw icon can only be rendered if it is also embedded by the application.
macro_rules! ui_icons {
    ($($icon:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(crate) enum UiIcon { $($icon),+ }

        impl UiIcon {
            const ALL: &'static [Self] = &[$(Self::$icon),+];

            pub(crate) fn path(self) -> SharedString {
                match self {
                    $(Self::$icon => gpui_kit::assets::IconName::$icon.path()),+
                }
            }
        }

        gpui_kit::assets::icon_assets!(PawIcons, [$($icon),+]);
    };
}

ui_icons!(
    House,
    Wifi,
    Server,
    Globe,
    GitBranch,
    List,
    LockOpen,
    Settings,
    ChevronDown,
    ChevronRight,
    Target,
    Gauge,
    Loader,
    Square,
    ListFilter,
    ListOrdered,
    Link,
    Ellipsis,
    Clock,
    Copy,
    ClipboardPaste,
    CloudDownload,
    FileText,
    ArrowDownAZ,
    RadioTower,
    RefreshCw,
    WifiOff,
    Eye,
    EyeOff,
    Search,
    SearchX,
    CircleCheck,
    CircleX,
    Close,
    ArrowUpRight,
    ArrowDownLeft,
);

pub(crate) const MARK: &str = "brand/paw-mark.svg";

pub(crate) struct PawAssets;

impl AssetSource for PawAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == MARK {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/paw-mark.svg"
            ))));
        }
        if let Some(bytes) = PawIcons.load(path)? {
            return Ok(Some(bytes));
        }
        // GPUI's menu, input and dialog controls also request their own icons.
        // The embedded lookup preserves Paw's Ok(None) result for unknown paths.
        Ok(gpui_kit::assets::Assets::get(path).map(|file| file.data))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut assets = gpui_kit::assets::Assets.list(path)?;
        assets.extend(
            UiIcon::ALL
                .iter()
                .map(|icon| icon.path())
                .filter(|name| name.starts_with(path)),
        );
        if MARK.starts_with(path) {
            assets.push(MARK.into());
        }
        assets.sort_unstable();
        assets.dedup();
        Ok(assets)
    }
}

#[cfg(any(target_os = "linux", windows))]
pub(crate) fn tray_pixel(x: i32, y: i32, size: i32) -> [u8; 4] {
    let pixels: &[u8] = match size {
        16 => include_bytes!("../assets/paw-mark-16.rgba"),
        24 => include_bytes!("../assets/paw-mark-24.rgba"),
        32 => include_bytes!("../assets/paw-mark-32.rgba"),
        _ => unreachable!("unsupported tray icon size"),
    };
    let offset = ((y * size + x) * 4) as usize;
    [
        pixels[offset + 3],
        pixels[offset],
        pixels[offset + 1],
        pixels[offset + 2],
    ]
}

#[cfg(test)]
mod tests {
    use super::{MARK, PawAssets, UiIcon};
    use gpui_kit::AssetSource;
    use std::collections::BTreeSet;

    #[test]
    fn desktop_loader_serves_every_app_and_default_component_icon() {
        let defaults = gpui_kit::assets::Assets.list("").unwrap();
        assert!(!defaults.is_empty());
        let expected: BTreeSet<_> = defaults
            .into_iter()
            .chain(UiIcon::ALL.iter().map(|icon| icon.path()))
            .chain(std::iter::once(MARK.into()))
            .collect();
        let listed = PawAssets.list("").unwrap();
        assert_eq!(listed, Vec::from_iter(expected));
        for path in &listed {
            let bytes = PawAssets
                .load(path)
                .unwrap()
                .unwrap_or_else(|| panic!("missing {path}"));
            assert!(String::from_utf8_lossy(&bytes).contains("<svg"), "{path}");
        }
        for prefix in ["icons/", "icons/chevron", "brand/"] {
            let matches: Vec<_> = listed
                .iter()
                .filter(|p| p.starts_with(prefix))
                .cloned()
                .collect();
            assert_eq!(PawAssets.list(prefix).unwrap(), matches);
        }
        for unknown in ["", "missing/asset.svg", "icons/paw-does-not-exist.svg"] {
            assert!(PawAssets.load(unknown).unwrap().is_none());
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn tray_assets_have_transparent_corners_and_an_opaque_center() {
        for size in [16, 24, 32] {
            assert!(super::tray_pixel(0, 0, size)[0] <= 1);
            assert_eq!(super::tray_pixel(size / 2, size / 2, size)[0], 255);
        }
    }
}
