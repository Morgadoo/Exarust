//! Renderer-independent adult human variation. No assets, engine or save format.
#![doc = include_str!("../README.md")]

use std::fmt;
use std::str::FromStr;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Body {
    #[default]
    Male,
    Female,
}

/// All continuous sliders are normalized. Age interpolates between young
/// adult and elderly, independent of stature. Hair and beard IDs are local
/// to the caller's catalogue; zero always means absent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub body: Body,
    pub height: f32,
    pub fullness: f32,
    pub muscle: f32,
    pub age: f32,
    pub skin: [f32; 2],
    pub hair: u16,
    pub wavy: bool,
    pub hair_colour: [u8; 3],
    pub beard: u16,
    pub face: FaceShape,
}

/// Number of available styles excluding the bare option.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Styles {
    pub hair: u16,
    pub beard: u16,
}

/// Optional per-person dynamics, independent of the appearance row and wardrobe.
/// The wind is an extra world-space acceleration in m/s². Stiffness is a
/// normalized preference for returning to the styled rest shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HairMotion {
    pub enabled: bool,
    pub stiffness: f32,
    pub damping: f32,
    pub drag: f32,
    pub gravity: f32,
    pub passes: u8,
    pub wind: [f32; 3],
}

impl Default for HairMotion {
    fn default() -> Self {
        Self {
            enabled: true,
            stiffness: 0.0,
            damping: 0.5,
            drag: 0.2,
            gravity: 1.0,
            passes: 2,
            wind: [0.0; 3],
        }
    }
}

impl HairMotion {
    pub fn validate(self) -> Result<Self, &'static str> {
        if ![self.stiffness, self.damping, self.drag]
            .into_iter()
            .all(|v| (0.0..=1.0).contains(&v))
        {
            return Err("stiffness, damping and drag in 0..1");
        }
        if !(0.0..=2.0).contains(&self.gravity) {
            return Err("gravity in 0..2");
        }
        if !(1..=8).contains(&self.passes) {
            return Err("1..8 constraint passes");
        }
        if !self.wind.into_iter().all(|v| (-20.0..=20.0).contains(&v)) {
            return Err("wind components in -20..20 m/s²");
        }
        Ok(self)
    }
}

struct Stream(u32);
impl Stream {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0
    }
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
    fn centre(&mut self) -> f32 {
        (self.unit() + self.unit()) * 0.5
    }
    fn pick(&mut self, n: u16) -> u16 {
        ((u64::from(self.next()) * (1 + u64::from(n))) >> 32) as u16
    }
}

impl Profile {
    pub fn seeded(seed: u32, body: Body, styles: Styles) -> Self {
        let mut r = Stream(seed ^ 0x7f4a_7c15);
        let height = r.centre();
        let fullness = r.centre();
        let muscle = r.centre();
        let age = r.unit();
        let skin = [r.unit(), r.unit()];
        let hair = r.pick(styles.hair);
        let wavy = r.unit() > 0.5;
        let hair_colour = [r.pick(255) as u8, r.pick(255) as u8, r.pick(255) as u8];
        let beard = if body == Body::Male {
            r.pick(styles.beard)
        } else {
            0
        };
        Self {
            body,
            height,
            fullness,
            muscle,
            age,
            skin,
            hair,
            wavy,
            hair_colour,
            beard,
            face: FaceShape::seeded(seed),
        }
    }
}

/// A space-separated, locale-independent v1 interchange row. The host
/// validates style IDs against its own library before rendering.
impl fmt::Display for Profile {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let body = if self.body == Body::Female { "F" } else { "M" };
        write!(
            out,
            "v1 {body} {} {} {} {} {} {} {} {} {} {} {} {}",
            self.height,
            self.fullness,
            self.muscle,
            self.age,
            self.skin[0],
            self.skin[1],
            self.hair,
            u8::from(self.wavy),
            self.hair_colour[0],
            self.hair_colour[1],
            self.hair_colour[2],
            self.beard
        )?;
        for value in self.face.controls() {
            write!(out, " {value}")?;
        }
        Ok(())
    }
}

impl FromStr for Profile {
    type Err = &'static str;
    fn from_str(row: &str) -> Result<Self, Self::Err> {
        let mut columns = row.split_whitespace();
        let mut next = || columns.next().ok_or("incomplete profile");
        if next()? != "v1" {
            return Err("unsupported profile version");
        }
        let body = match next()? {
            "F" => Body::Female,
            "M" => Body::Male,
            _ => return Err("expected F or M"),
        };
        let unit = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| (0.0..=1.0).contains(v))
                .ok_or("expected 0..1")
        };
        let (height, fullness, muscle, age) = (
            unit(next()?)?,
            unit(next()?)?,
            unit(next()?)?,
            unit(next()?)?,
        );
        let skin = [unit(next()?)?, unit(next()?)?];
        let hair = next()?.parse().map_err(|_| "invalid haircut")?;
        let wavy = match next()? {
            "0" => false,
            "1" => true,
            _ => return Err("expected 0 or 1"),
        };
        let mut hair_colour = [0; 3];
        for v in &mut hair_colour {
            *v = next()?.parse().map_err(|_| "invalid hair colour")?;
        }
        let beard = next()?.parse().map_err(|_| "invalid beard")?;
        let mut face = [0.0; 6];
        for v in &mut face {
            *v = unit(next()?)? * 2.0 - 1.0;
        }
        if columns.next().is_some() {
            return Err("unexpected profile fields");
        }
        Ok(Self {
            body,
            height,
            fullness,
            muscle,
            age,
            skin,
            hair,
            wavy,
            hair_colour,
            beard,
            face: FaceShape::from_controls(face),
        })
    }
}

/// One word per region; hosts assign their own sub-part and layer bits.
pub fn overlaps(a: &[u64], b: &[u64]) -> bool {
    a.iter().zip(b).any(|(x, y)| x & y != 0)
}

/// Signed controls: jaw, cheek, nose, eye spacing, lips, chin. The mesh
/// adapter supplies head-local metres, +Y up, +Z forward, X centred.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FaceShape([i8; 6]);

impl FaceShape {
    pub fn from_controls(values: [f32; 6]) -> Self {
        Self(values.map(|v| (v.clamp(-1.0, 1.0) * 100.0).round() as i8))
    }
    pub fn controls(self) -> [f32; 6] {
        self.0.map(|v| (f32::from(v) + 100.0) / 200.0)
    }
    pub fn key(self) -> [i8; 6] {
        self.0
    }
    pub fn seeded(seed: u32) -> Self {
        let mut r = Stream(seed ^ 0x9e37_79b9);
        Self::from_controls(std::array::from_fn(|_| (r.unit() + r.unit() - 1.0) * 0.9))
    }

    pub fn deform(self, p: [f32; 3], eye: [f32; 3]) -> [f32; 3] {
        let [jaw, cheek, nose, eyes, lips, chin] = self.0.map(|x| f32::from(x) * 0.01);
        let x = p[0].abs();
        let y = p[1] - eye[1];
        let z = p[2] - eye[2];
        let field = |centre: f32, radius: f32, v: f32| {
            let t = (1.0 - ((v - centre) / radius).abs()).max(0.0);
            t * t * (3.0 - 2.0 * t)
        };
        let front = ((z + 0.080) / 0.062).clamp(0.0, 1.0);
        let side = (p[0] / 0.019).clamp(-1.0, 1.0);
        let jaw_line = field(-0.078, 0.057, y) * field(0.046, 0.048, x);
        let cheeks = field(-0.031, 0.035, y) * field(0.043, 0.037, x);
        let bridge = field(-0.031, 0.043, y) * field(0.0, 0.024, x);
        let sockets = field(0.0, 0.035, y) * field(0.031, 0.039, x);
        let mouth = field(-0.064, 0.021, y) * field(0.0, 0.034, x);
        let tip = field(-0.101, 0.031, y) * field(0.0, 0.052, x);
        [
            p[0] + front
                * side
                * (0.008 * jaw * jaw_line + 0.004 * cheek * cheeks + 0.003 * eyes * sockets),
            p[1] - front * 0.006 * chin * tip,
            p[2] + front
                * (0.008 * nose * bridge
                    + 0.004 * cheek * cheeks
                    + 0.003 * lips * mouth
                    + 0.003 * chin * tip),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portable_profiles_round_trip() {
        for seed in 0..512 {
            for body in [Body::Male, Body::Female] {
                let p = Profile::seeded(seed, body, Styles { hair: 12, beard: 6 });
                assert_eq!(p.to_string().parse::<Profile>(), Ok(p));
                assert_eq!(Profile::seeded(seed, body, Styles::default()).face, p.face);
                assert!(p.hair <= 12 && p.beard <= 6);
                if body == Body::Female {
                    assert_eq!(p.beard, 0);
                }
            }
        }
    }
    #[test]
    fn malformed_profiles_are_errors() {
        let p = Profile::seeded(10, Body::Male, Styles::default()).to_string();
        for row in [
            "v1".to_string(),
            format!("{p} 2"),
            p.replace("v1 M", "v1 X"),
            p.replacen("v1 M ", "v1 M NaN ", 1),
        ] {
            assert!(row.parse::<Profile>().is_err());
        }
    }
    #[test]
    fn clothing_uses_the_hosts_own_layers() {
        assert!(overlaps(&[1, 2], &[0, 6]));
        assert!(!overlaps(&[1, 2], &[2, 1]));
    }
}
