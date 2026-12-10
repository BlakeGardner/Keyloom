//! The line icons the interface draws: Lucide's, as GPUI Kit ships
//! them. The kit embeds the icons its own components use; the few more
//! Keyloom draws are embedded here, by name, and nothing else of the
//! catalog is.

use std::borrow::Cow;

use gpui_kit::assets::{Assets as KitAssets, IconName};
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::{AssetSource, Result, SharedString};

gpui_kit::assets::icon_assets!(
    Extra,
    [
        CornerDownLeft,
        Keyboard,
        Layers,
        LayoutGrid,
        LifeBuoy,
        List,
        Wrench,
        ZoomIn
    ]
);

/// Every asset the application draws: the kit's, and the icons above.
#[derive(Clone, Copy, Debug, Default)]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match Extra.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => KitAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = KitAssets.list(path)?;
        paths.extend(Extra.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

/// An icon in the size the interface's controls use.
pub fn icon(name: IconName) -> Icon {
    Icon::new(name).small()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every icon the interface names, so a missing one fails here
    /// rather than drawing nothing.
    const DRAWN: [IconName; 17] = [
        IconName::ChevronDown,
        IconName::ChevronRight,
        IconName::Close,
        IconName::CornerDownLeft,
        IconName::Delete,
        IconName::Info,
        IconName::Keyboard,
        IconName::Layers,
        IconName::LayoutGrid,
        IconName::LifeBuoy,
        IconName::List,
        IconName::Menu,
        IconName::Minus,
        IconName::Plus,
        IconName::Search,
        IconName::Wrench,
        IconName::ZoomIn,
    ];

    #[test]
    fn every_icon_the_interface_draws_is_embedded() {
        for name in DRAWN {
            let path = name.path();
            let svg = Assets.load(&path).expect("loading an asset cannot fail");
            let svg = svg.unwrap_or_else(|| panic!("{path} is not embedded"));
            assert!(
                svg.starts_with(b"<svg"),
                "{path} is not an SVG: {:?}",
                &svg[..svg.len().min(16)]
            );
        }
    }
}
