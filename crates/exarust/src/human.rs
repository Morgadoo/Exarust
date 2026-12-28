//! Named appearance overrides shared by the character viewer and player spawn.
//! The picker axes are visual controls, not anthropometric measurements.

use exa_assets::face::FaceShape;
use exa_formats::characters::{CharacterRecord, DEFAULT_HAIR_COLOUR};
use exa_formats::morph::Physique;
use exa_human::{Body, Profile};

pub(crate) fn profile_row(line: &str) -> Result<Profile, &'static str> {
    let p = line.parse::<Profile>()?;
    if p.hair > 12 || p.beard > 6 || (p.body == Body::Female && p.beard != 0) {
        return Err("expected hair 0..12, beard 0..6 for men or 0 for women");
    }
    Ok(p)
}

pub(crate) fn profile_record(p: &Profile) -> CharacterRecord {
    CharacterRecord {
        female: p.body == Body::Female,
        physique: [p.fullness, 1.0 - p.muscle],
        height: 1.0 - 2.0 * p.height,
        age: p.age,
        skin: exa_game::create::appearance_words(p.skin),
        hair_style: p.hair.into(),
        hair_colour: [p.hair_colour[0], p.hair_colour[1], p.hair_colour[2], 0],
        profession_rest: (u32::from(p.beard) << 20) | (u32::from(p.wavy) << 16),
        search_seed: 1,
        ..Default::default()
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Appearance {
    pub seed: Option<u32>,
    pub profile: Option<Profile>,
    pub pigment: Option<exa_character::hair::HairPigment>,
    pub motion: Option<exa_human::HairMotion>,
    face: Option<FaceShape>,
    pub wardrobe: Option<exa_character::wardrobe::Wardrobe>,
    female: Option<bool>,
    fullness: Option<f32>,
    muscle: Option<f32>,
    height: Option<f32>,
    age: Option<f32>,
    tone: Option<[u16; 2]>,
    style: Option<u32>,
    colour: Option<[u8; 3]>,
    wavy: Option<bool>,
    beard: Option<u32>,
}

fn unit(s: &str) -> Result<f32, &'static str> {
    s.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| (0.0..=1.0).contains(v))
        .ok_or("0..1")
}

impl Appearance {
    pub fn set(&mut self, flag: &str, value: &str) -> Result<(), &'static str> {
        match flag {
            "--hair-physics" | "--hair-stiffness" | "--hair-damping" | "--hair-drag"
            | "--hair-gravity" | "--hair-passes" | "--hair-wind" => {
                let mut m = self.motion.unwrap_or_default();
                match flag {
                    "--hair-physics" => {
                        m.enabled = match value {
                            "on" => true,
                            "off" => false,
                            _ => return Err("on or off"),
                        }
                    }
                    "--hair-stiffness" => m.stiffness = unit(value)?,
                    "--hair-damping" => m.damping = unit(value)?,
                    "--hair-drag" => m.drag = unit(value)?,
                    "--hair-gravity" => m.gravity = value.parse().map_err(|_| "gravity in 0..2")?,
                    "--hair-passes" => {
                        m.passes = value.parse().map_err(|_| "1..8 constraint passes")?
                    }
                    "--hair-wind" => {
                        let mut fields = value.split(',');
                        for v in &mut m.wind {
                            *v = fields
                                .next()
                                .ok_or("x,y,z")?
                                .trim()
                                .parse()
                                .map_err(|_| "x,y,z")?;
                        }
                        if fields.next().is_some() {
                            return Err("x,y,z");
                        }
                    }
                    _ => unreachable!(),
                }
                self.motion = Some(m.validate()?);
            }
            "--hair-pigment" => {
                let mut values = value.split(',');
                let mut next = || unit(values.next().ok_or("melanin,redness,white")?);
                let pigment = exa_character::hair::HairPigment {
                    melanin: next()?,
                    redness: next()?,
                    white: next()?,
                };
                if values.next().is_some() {
                    return Err("melanin,redness,white in 0..1");
                }
                self.pigment = Some(pigment);
            }
            "--wardrobe" => {
                use exa_character::wardrobe::Wardrobe;
                self.wardrobe = Some(match value {
                    "casual" => Wardrobe::Casual,
                    "workwear" => Wardrobe::Workwear,
                    "classic" => Wardrobe::Classic,
                    _ => return Err("casual, workwear or classic"),
                });
            }
            "--face" => {
                let mut fields = value.split(',');
                let mut controls = [0.0; 6];
                for v in &mut controls {
                    *v = unit(
                        fields
                            .next()
                            .ok_or("jaw,cheeks,nose,eyes,lips,chin in 0..1")?,
                    )? * 2.0
                        - 1.0;
                }
                if fields.next().is_some() {
                    return Err("six face values");
                }
                self.face = Some(FaceShape::from_controls(controls));
            }
            "--human-seed" => {
                self.seed = Some(value.parse().map_err(|_| "an unsigned 32-bit seed")?)
            }
            "--gender" => {
                self.female = Some(match value {
                    "male" => false,
                    "female" => true,
                    _ => return Err("male or female"),
                })
            }
            "--body-fat" => self.fullness = Some(unit(value)?),
            "--muscle" => self.muscle = Some(unit(value)?),
            "--height" => self.height = Some(1.0 - 2.0 * unit(value)?),
            "--age" => self.age = Some(unit(value)?),
            "--skin-tone" => {
                let (u, v) = value.split_once(',').ok_or("u,v in 0..1")?;
                self.tone = Some(exa_game::create::appearance_words([unit(u)?, unit(v)?]));
            }
            "--hair" => {
                self.style = Some(value.parse().map_err(|_| "a non-negative style number")?)
            }
            "--hair-colour" => {
                let mut bytes = value.split(',').map(|s| s.trim().parse::<u8>().ok());
                let [Some(Some(h)), Some(Some(s)), Some(Some(v)), None] =
                    std::array::from_fn(|_| bytes.next())
                else {
                    return Err("three colour bytes h,s,v");
                };
                self.colour = Some([h, s, v]);
            }
            "--hair-type" => {
                self.wavy = Some(match value {
                    "straight" => false,
                    "wavy" => true,
                    _ => return Err("straight or wavy"),
                })
            }
            "--beard" => self.beard = Some(value.parse().ok().filter(|&v| v <= 6).ok_or("0..6")?),
            _ => return Err("an appearance option"),
        }
        Ok(())
    }

    pub fn face(&self) -> FaceShape {
        self.face
            .or_else(|| self.profile.map(|p| p.face))
            .or_else(|| self.seed.map(FaceShape::seeded))
            .unwrap_or_default()
    }

    pub fn clothes(&self, explicit: &[String]) -> Vec<String> {
        match self.wardrobe {
            Some(style) if explicit.is_empty() => style.models(),
            _ => explicit.to_vec(),
        }
    }

    /// Full shape first, then named overrides. Unspecified fields, including
    /// the fourth colour byte and unrelated profession bits, survive edits.
    pub fn apply(&self, record: &mut CharacterRecord, shape: Option<Physique>) {
        if let Some(p) = shape {
            record.physique = p.build;
            record.height = p.height;
            record.female = p.female;
            record.age = p.age;
            record.feral = p.feral;
        }
        record.female = self.female.unwrap_or(record.female);
        record.physique[0] = self.fullness.unwrap_or(record.physique[0]);
        if let Some(muscle) = self.muscle {
            record.physique[1] = 1.0 - muscle;
        }
        record.height = self.height.unwrap_or(record.height);
        record.age = self.age.unwrap_or(record.age);
        record.skin = self.tone.unwrap_or(record.skin);
        record.hair_style = self.style.unwrap_or(record.hair_style);
        if let Some(colour) = self.colour {
            record.hair_colour[..3].copy_from_slice(&colour);
        }
        if let Some(wavy) = self.wavy {
            record.profession_rest =
                exa_game::create::set_hair_visible(record.profession_rest as i32, wavy) as u32;
        }
        if let Some(beard) = self.beard {
            record.profession_rest = (record.profession_rest & !0xf0_0000) | (beard << 20);
        }
    }

    pub fn preview(
        &self,
        race: u8,
        shape: Option<Physique>,
        items: &[exa_formats::objdb::Item],
        outfit: &[String],
    ) -> CharacterRecord {
        use exa_game::arena_outfit::{ItemFacts, Lcg, OutfitTables, ProfessionCatalog};
        use exa_game::arena_records::{GeneratedFighter, generated_record};
        let mut record = if let Some(p) = &self.profile {
            profile_record(p)
        } else if let Some(seed) = self.seed {
            let facts: std::collections::HashMap<_, _> = items
                .iter()
                .map(|i| (i.id, ItemFacts::of_item(i)))
                .collect();
            let tables = OutfitTables::build(|id| facts.get(&id.0).cloned());
            let fighter = GeneratedFighter::generic(exa_game::arena_spawn::generic_plan(2, 2));
            generated_record(
                &fighter,
                &mut Lcg::new(seed),
                &tables,
                &mut ProfessionCatalog::default(),
                &mut 0,
            )
        } else {
            CharacterRecord {
                race,
                physique: Physique::NEUTRAL.build,
                skin: exa_assets::human_skin::MIDDLE_TONE,
                hair_colour: DEFAULT_HAIR_COLOUR,
                search_seed: 3,
                ..Default::default()
            }
        };
        self.apply(&mut record, shape);
        let requested = std::mem::take(&mut record.worn);
        let mut data = exa_character::record::CharacterData::of_record(record);
        let outfit = self.clothes(outfit);
        if outfit.is_empty() {
            for entry in requested {
                data.wear_garment(entry, |id| items.iter().find(|i| i.id == id));
            }
        } else {
            data.dress_models(&outfit, items);
        }
        data.into_record()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hair_motion_is_independent_of_appearance_and_validated() {
        let mut a = Appearance::default();
        let record = a.preview(0, None, &[], &[]);
        assert!(a.motion.is_none());
        for (flag, value) in [
            ("--hair-physics", "off"),
            ("--hair-gravity", "0"),
            ("--hair-damping", "1"),
            ("--hair-stiffness", "0.3"),
            ("--hair-drag", "0.2"),
            ("--hair-passes", "5"),
            ("--hair-wind", "-4,0,1"),
        ] {
            a.set(flag, value).unwrap();
        }
        let motion = a.motion.unwrap();
        assert!(!motion.enabled);
        assert_eq!(motion.wind, [-4., 0., 1.]);
        assert_eq!(
            (
                motion.gravity,
                motion.damping,
                motion.stiffness,
                motion.drag,
                motion.passes
            ),
            (0., 1., 0.3, 0.2, 5)
        );
        for (flag, value) in [
            ("--hair-physics", "false"),
            ("--hair-gravity", "NaN"),
            ("--hair-damping", "-1"),
            ("--hair-passes", "9"),
            ("--hair-passes", "0"),
            ("--hair-wind", "0,2"),
            ("--hair-wind", "1,0,0,0"),
            ("--hair-wind", "0,0,inf"),
        ] {
            assert!(a.set(flag, value).is_err());
        }
        assert_eq!(a.motion, Some(motion));
        assert_eq!(a.preview(0, None, &[], &[]), record);
    }

    #[test]
    fn explicit_pigments_override_only_the_rendered_hair() {
        let mut a = Appearance::default();
        a.set("--hair-colour", "33,77,18").unwrap();
        let expected = a.preview(0, None, &[], &[]);
        a.set("--hair-pigment", "0.88,0.12,0.3").unwrap();
        assert_eq!(a.pigment.unwrap().coefficients().w, 0.3);
        assert_eq!(a.preview(0, None, &[], &[]), expected);
        for bad in ["1,0", "NaN,0,1", "0,0,0,0", "0,2,0", "1,0,-1"] {
            assert!(a.set("--hair-pigment", bad).is_err());
        }
    }

    #[test]
    fn portable_rows_reproduce_sheet_features_in_the_animated_view() {
        for body in [Body::Male, Body::Female] {
            let p = Profile::seeded(407, body, exa_human::Styles { hair: 12, beard: 6 });
            let mut a = Appearance {
                profile: Some(profile_row(&p.to_string()).unwrap()),
                ..Default::default()
            };
            assert_eq!(a.face(), p.face);
            let mut expected = profile_record(&p);
            assert_eq!(a.preview(0, None, &[], &[]), expected);
            a.set("--age", "1").unwrap();
            expected.age = 1.0;
            assert_eq!(a.preview(0, None, &[], &[]), expected);
            assert!(profile_row(&Profile { hair: 13, ..p }.to_string()).is_err());
            assert!(
                profile_row(
                    &Profile {
                        body: Body::Female,
                        beard: 1,
                        ..p
                    }
                    .to_string()
                )
                .is_err()
            );
        }
    }

    #[test]
    fn identity_and_wardrobe_have_independent_overrides() {
        let mut a = Appearance {
            seed: Some(19),
            ..Default::default()
        };
        let face = a.face();
        a.set("--wardrobe", "casual").unwrap();
        assert_eq!(a.face(), face);
        assert_eq!(a.clothes(&["shirt_b".into()]), ["shirt_b"]);
        assert_eq!(a.clothes(&[]).len(), 3);
        a.set("--face", "0.5,0.5,0.5,0.5,0.5,0.5").unwrap();
        assert_eq!(a.face(), FaceShape::default());
        for bad in ["1,1,1,1,1", "1,1,1,1,1,1,1", "0,0,NaN,0,0,0"] {
            assert!(a.set("--face", bad).is_err());
        }
    }

    #[test]
    fn a_seed_repeats_and_manual_edits_keep_the_other_draws() {
        let mut a = Appearance {
            seed: Some(1),
            ..Default::default()
        };
        let first = a.preview(0, None, &[], &[]);
        assert_eq!(a.preview(0, None, &[], &[]), first);
        a.set("--height", "0").unwrap();
        let short = a.preview(0, None, &[], &[]);
        assert_eq!(short.height, 1.0);
        assert_eq!(short.hair_colour, first.hair_colour);
        assert_eq!(short.physique, first.physique);
        a.seed = Some(2);
        assert_ne!(a.preview(0, None, &[], &[]).physique, first.physique);
    }

    #[test]
    fn generated_humans_have_compatible_outfits() {
        let Some(dir) = std::env::var_os("EXANIMA_DIR") else {
            return;
        };
        let game = exa_assets::GameData::open(dir).unwrap();
        let items = exa_character::objdb_items(&game);
        let find = |id| items.iter().find(|i| i.id == id).unwrap();
        let mut sexes = [0; 2];
        for seed in 1..=32 {
            let a = Appearance {
                seed: Some(seed),
                ..Default::default()
            };
            let r = a.preview(0, None, &items, &[]);
            sexes[r.female as usize] += 1;
            assert_eq!(r.race, 0);
            assert!(r.hair_style <= 12);
            assert!(!r.worn.is_empty());
            for (index, w) in r.worn.iter().enumerate() {
                let garment = find(w.id);
                for other in &r.worn[..index] {
                    assert!(
                        garment
                            .occupancy
                            .iter()
                            .zip(find(other.id).occupancy)
                            .all(|(a, b)| a & b == 0)
                    );
                }
            }
        }
        assert!(sexes.iter().all(|n| *n > 0));
    }

    #[test]
    fn named_controls_override_raw_shape_independent_of_order() {
        let (opts, _, _) = super::super::parse_command_line(
            "character --height 1 --gender female --body-fat 0.25 --muscle 0.75 --age 0.4 --skin-tone 0.5,1 --physique 1,1,1,0,0.2,0"
                .split_whitespace().map(str::to_owned).collect()).unwrap();
        let record = opts.appearance.preview(0, opts.physique, &[], &[]);
        assert_eq!(record.skin, [32768, 65535]);
        assert_eq!(
            Physique::of_record(&record),
            Physique {
                build: [0.25, 0.25],
                height: -1.0,
                age: 0.4,
                female: true,
                feral: 0.2,
            }
        );
        let stats = exa_formats::character_stats::CharacterStats::derive(
            &record,
            None,
            exa_formats::character_stats::Spawn {
                story: false,
                dead: false,
            },
        );
        assert_eq!(stats.height, -1.0);
    }

    #[test]
    fn hair_edits_preserve_unrelated_record_fields() {
        let mut r = CharacterRecord {
            profession_rest: 0x8000_0000,
            hair_colour: [0, 0, 0, 42],
            ..CharacterRecord::reset()
        };
        let mut a = Appearance::default();
        for (k, v) in [
            ("--hair", "8"),
            ("--hair-type", "wavy"),
            ("--hair-colour", "100,0,250"),
            ("--beard", "6"),
        ] {
            a.set(k, v).unwrap();
        }
        a.apply(&mut r, None);
        assert_eq!((r.hair_style, r.hair_colour), (8, [100, 0, 250, 42]));
        assert_eq!(r.profession_rest, 0x8061_0000);
        assert_eq!(r.physique, [0.5; 2]);
        a.set("--hair-type", "straight").unwrap();
        a.apply(&mut r, None);
        assert_eq!(r.profession_rest, 0x8060_0000);
    }

    #[test]
    fn invalid_inputs_do_not_reach_mesh_generation() {
        let mut a = Appearance::default();
        for (k, v) in [
            ("--muscle", "NaN"),
            ("--age", "inf"),
            ("--height", "1.01"),
            ("--body-fat", "-1"),
            ("--hair", "-1"),
            ("--hair-colour", "1,2,256"),
            ("--hair-colour", "1,2,3,4"),
            ("--beard", "7"),
            ("--skin-tone", "0"),
        ] {
            assert!(a.set(k, v).is_err());
        }
        assert_eq!(
            Physique::of_record(&a.preview(0, None, &[], &[])),
            Physique::NEUTRAL
        );
    }
}
