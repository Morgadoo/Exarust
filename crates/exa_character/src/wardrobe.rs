//! Everyday outfit recipes. The fit, layer occupancy, occlusion and skin
//! weights still belong to each garment. Only the outer fabric is restyled.

use bevy::prelude::*;
use exa_render::material::{ExaMaterial, flags2, linear_rgb};

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wardrobe {
    Casual,
    Workwear,
    Classic,
}

impl Wardrobe {
    pub fn models(self) -> Vec<String> {
        let pieces: &[&str] = match self {
            Self::Casual => &["shirty_a", "trouser_a", "shoes_a"],
            Self::Workwear => &["shirt_b", "trouser_a", "belt_a", "boots_b"],
            Self::Classic => &["shirt_b", "trouser_a", "waistcoat_a", "shoes_b"],
        };
        pieces.iter().map(|s| s.to_string()).collect()
    }

    /// Return a private material for the textile runs only. Trim, shoes,
    /// buckles, leather and the source material retain their original maps.
    pub(crate) fn textile(self, model: &str, material: &ExaMaterial) -> Option<ExaMaterial> {
        let colour = match model.to_ascii_lowercase().as_str() {
            "shirt_b" | "shirty_a" => match self {
                Self::Casual => [0.26, 0.53, 0.57],
                Self::Workwear => [0.66, 0.38, 0.22],
                Self::Classic => [0.79, 0.80, 0.76],
            },
            "trouser_a" => match self {
                Self::Casual => [0.23, 0.32, 0.46],
                Self::Workwear => [0.34, 0.36, 0.26],
                Self::Classic => [0.22, 0.24, 0.27],
            },
            "waistcoat_a" => [0.25, 0.27, 0.32],
            _ => return None,
        };
        let mut cloth = material.clone();
        cloth.params.diffuse = linear_rgb(colour).extend(material.params.diffuse.w);
        cloth.params.flags2 |= flags2::WOVEN;
        Some(cloth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_textile_variant_never_repaints_other_wearers_or_metal() {
        let source = ExaMaterial::default();
        let denim = Wardrobe::Casual.textile("Trouser_A", &source).unwrap();
        assert_ne!(denim.params.diffuse, source.params.diffuse);
        assert_ne!(denim.params.flags2 & flags2::WOVEN, 0);
        assert_eq!(source.params.flags2 & flags2::WOVEN, 0);
        assert!(Wardrobe::Casual.textile("helm_b", &source).is_none());
    }

    #[test]
    fn each_preset_fits_without_displacing_a_required_piece() {
        let Some(dir) = std::env::var_os("EXANIMA_DIR") else {
            return;
        };
        let game = exa_assets::GameData::open(dir).unwrap();
        let items = crate::objdb_items(&game);
        for style in [Wardrobe::Casual, Wardrobe::Workwear, Wardrobe::Classic] {
            let mut data = crate::record::CharacterData::new();
            let models = style.models();
            data.dress_models(&models, &items);
            let fitted = exa_world::record_look(&data, |id| items.iter().find(|i| i.id == id));
            assert_eq!(
                fitted
                    .worn
                    .iter()
                    .map(|w| w.model.to_ascii_lowercase())
                    .collect::<Vec<_>>(),
                models,
                "{style:?}"
            );
        }
    }
}
