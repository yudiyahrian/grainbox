//! Turns the world into a picture.
//!
//! Every grain has a color from a small table. Things that glow also put light into a coarse grid
//! (one cell for 4 x 4 grains), which is blurred twice and then added to everything around.

use crate::material::Material;
use crate::world::{BLOSSOM, Gravity, World};
use egui::{Color32, ColorImage};

/// Grains per side of a cell of light.
const CELL: usize = 4;
/// How far the light reaches, in cells.
const REACH: usize = 7;
const SHADES: usize = 16;

pub struct Renderer {
    palette: Vec<[[u8; 3]; SHADES]>,
    light: Vec<[f32; 3]>,
    blurred: Vec<[f32; 3]>,
}

impl Default for Renderer {
    fn default() -> Self {
        let palette = Material::ALL.map(|kind| std::array::from_fn(|n| shade(kind, n as f32 / (SHADES - 1) as f32)));
        Self { palette: palette.to_vec(), light: Vec::new(), blurred: Vec::new() }
    }
}

/// The darkest and the brightest color of a material.
const fn colors(kind: Material) -> ([u8; 3], [u8; 3]) {
    match kind {
        Material::Air | Material::Frame => ([16, 20, 38], [16, 20, 38]),
        Material::Sand => ([206, 152, 78], [246, 208, 132]),
        Material::Water => ([34, 98, 176], [44, 114, 194]),
        Material::Fire => ([255, 170, 60], [255, 226, 130]),
        Material::Wood => ([98, 62, 38], [134, 90, 56]),
        Material::Stone => ([92, 96, 110], [124, 128, 142]),
        Material::Oil => ([58, 44, 66], [70, 54, 78]),
        Material::Lava => ([214, 62, 18], [255, 156, 46]),
        Material::Acid => ([134, 204, 44], [166, 232, 70]),
        Material::Ice => ([160, 208, 234], [204, 236, 250]),
        Material::Seed => ([198, 178, 110], [226, 214, 150]),
        Material::Gunpowder => ([52, 54, 62], [88, 90, 98]),
        Material::Tap => ([188, 138, 46], [226, 180, 82]),
        Material::Plant => ([44, 122, 58], [104, 178, 78]),
        Material::Ember => ([148, 34, 14], [250, 128, 40]),
        Material::Smoke => ([88, 88, 104], [116, 114, 130]),
        Material::Steam => ([178, 194, 216], [212, 224, 240]),
    }
}

fn shade(kind: Material, t: f32) -> [u8; 3] {
    let (dark, bright) = colors(kind);
    std::array::from_fn(|n| (f32::from(dark[n]) + (f32::from(bright[n]) - f32::from(dark[n])) * t) as u8)
}

impl Renderer {
    /// Where the light comes from, and how much of it.
    const fn glow(kind: Material) -> Option<[f32; 3]> {
        match kind {
            Material::Fire => Some([150.0, 72.0, 18.0]),
            Material::Ember => Some([70.0, 25.0, 5.0]),
            Material::Lava => Some([90.0, 33.0, 7.0]),
            Material::Acid => Some([4.0, 10.0, 1.0]),
            _ => None,
        }
    }

    pub fn paint(&mut self, world: &World) -> ColorImage {
        let (width, height) = (world.width(), world.height());
        let columns = width.div_ceil(CELL);
        let lit = self.collect_light(world, columns, height.div_ceil(CELL));

        let mut pixels = Vec::with_capacity(width * height);
        let time = (world.steps() / 9) as usize;
        for y in 0..height {
            let night = sky(y as f32 / height as f32);
            let row = world.row(y);
            for (x, grain) in row.iter().enumerate() {
                let shade = usize::from(grain.shade) >> 4;
                let mut color = self.palette[grain.kind as usize][shade].map(f32::from);
                match grain.kind {
                    Material::Air => {
                        color = if is_star(x, y, height) { mix(night, [220.0, 214.0, 235.0], 0.55) } else { night }
                    }
                    // The older a flame, the darker it is.
                    Material::Fire => {
                        let heat = (f32::from(grain.life) / 40.0).min(1.0);
                        color = [255.0, 70.0 + 170.0 * heat, 20.0 + 130.0 * heat * heat];
                    }
                    Material::Lava | Material::Ember => {
                        let wave = (shade + time) % (2 * SHADES);
                        let n = if wave < SHADES { wave } else { 2 * SHADES - 1 - wave };
                        color = self.palette[grain.kind as usize][n].map(f32::from);
                    }
                    Material::Smoke => color = mix(night, color, (f32::from(grain.life) / 200.0).min(0.6)),
                    Material::Steam => color = mix(night, color, (f32::from(grain.life) / 500.0).min(0.32)),
                    Material::Plant if grain.shade >= BLOSSOM => {
                        const PETALS: [[f32; 3]; 4] = [
                            [246.0, 150.0, 186.0],
                            [250.0, 212.0, 110.0],
                            [242.0, 236.0, 246.0],
                            [190.0, 150.0, 238.0],
                        ];
                        color = PETALS[usize::from(grain.shade) % PETALS.len()];
                    }
                    Material::Water | Material::Oil | Material::Acid if is_surface(world, x, y) => {
                        color = mix(color, [235.0, 245.0, 255.0], 0.4);
                    }
                    _ => {}
                }
                if lit {
                    let light = self.light[y / CELL * columns + x / CELL];
                    let air = grain.kind.gives_way();
                    for (color, light) in color.iter_mut().zip(light) {
                        *color += light * if air { 0.8 } else { 0.25 + *color / 190.0 };
                    }
                }
                pixels.push(Color32::from_rgb(color[0] as u8, color[1] as u8, color[2] as u8));
            }
        }
        for flying in world.flying() {
            // The frame is part of the coordinates of flying grains.
            let (x, y) = ((flying.x as usize).wrapping_sub(1), (flying.y as usize).wrapping_sub(1));
            if x < width && y < height {
                let [r, g, b] = self.palette[flying.grain.kind as usize][usize::from(flying.grain.shade) >> 4];
                pixels[y * width + x] = Color32::from_rgb(r, g, b);
            }
        }
        ColorImage::new([width, height], pixels)
    }

    /// Returns whether there is any light at all.
    fn collect_light(&mut self, world: &World, columns: usize, rows: usize) -> bool {
        self.light.clear();
        self.light.resize(columns * rows, [0.0; 3]);
        let mut any = false;
        for y in 0..world.height() {
            for (x, grain) in world.row(y).iter().enumerate() {
                if let Some(glow) = Self::glow(grain.kind) {
                    let cell = &mut self.light[y / CELL * columns + x / CELL];
                    for (sum, glow) in cell.iter_mut().zip(glow) {
                        *sum += glow;
                    }
                    any = true;
                }
            }
        }
        if any {
            for _ in 0..2 {
                self.blurred.resize(self.light.len(), [0.0; 3]);
                blur(&self.light, &mut self.blurred, columns, rows, 1, columns);
                blur(&self.blurred, &mut self.light, rows, columns, columns, 1);
            }
            // A big fire is brighter than a small one, but it must not wash everything out.
            for light in &mut self.light {
                let strongest = light.iter().fold(0.0, |a: f32, &b| a.max(b));
                *light = light.map(|value| value / (1.0 + strongest / 230.0));
            }
        }
        any
    }
}

/// Replaces every cell by the mean of its neighbors along one line, for all lines. A running sum
/// makes the time independent of the reach.
fn blur(from: &[[f32; 3]], to: &mut [[f32; 3]], length: usize, lines: usize, step: usize, line_step: usize) {
    let weight = 1.0 / (2 * REACH + 1) as f32;
    for line in 0..lines {
        let start = line * line_step;
        let mut sum = [0.0; 3];
        let add = |sum: &mut [f32; 3], n: usize, sign: f32| {
            for (sum, value) in sum.iter_mut().zip(from[start + n * step]) {
                *sum += sign * value;
            }
        };
        for n in 0..REACH.min(length) {
            add(&mut sum, n, 1.0);
        }
        for n in 0..length {
            if n + REACH < length {
                add(&mut sum, n + REACH, 1.0);
            }
            if n > REACH {
                add(&mut sum, n - REACH - 1, -1.0);
            }
            to[start + n * step] = sum.map(|value| (value * weight).max(0.0));
        }
    }
}

/// The color behind everything: a clear night with a little light left at the horizon.
fn sky(t: f32) -> [f32; 3] {
    let (top, middle, bottom) = ([13.0, 16.0, 36.0], [28.0, 32.0, 66.0], [66.0, 50.0, 84.0]);
    if t < 0.6 { mix(top, middle, t / 0.6) } else { mix(middle, bottom, (t - 0.6) / 0.4) }
}

/// A few stars in the upper half. Always in the same places.
fn is_star(x: usize, y: usize, height: usize) -> bool {
    let mixed = (x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77)) as u32;
    let mixed = (mixed ^ mixed >> 15).wrapping_mul(0x2C1B_3C6D);
    (mixed ^ mixed >> 13).is_multiple_of(1200) && y < height / 2
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|n| a[n] + (b[n] - a[n]) * t)
}

/// Whether there is air on top of this grain. Where the top is depends on how the box is turned.
fn is_surface(world: &World, x: usize, y: usize) -> bool {
    let above = match world.gravity() {
        Gravity::Down => (y > 0).then(|| world.grain(x, y - 1)),
        Gravity::Up => (y + 1 < world.height()).then(|| world.grain(x, y + 1)),
        Gravity::Left => (x + 1 < world.width()).then(|| world.grain(x + 1, y)),
        Gravity::Right => (x > 0).then(|| world.grain(x - 1, y)),
    };
    above.is_some_and(|grain| grain.kind.gives_way())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brightness(image: &ColorImage, x: usize, y: usize) -> u32 {
        let color = image.pixels()[y * image.resolution()[0] + x];
        u32::from(color.r()) + u32::from(color.g()) + u32::from(color.b())
    }

    #[test]
    fn fire_lights_up_what_is_near() {
        let mut world = World::new(160, 100, 1);
        let dark = Renderer::default().paint(&world);
        for x in 70..90 {
            for y in 80..90 {
                world.set(x, y, Material::Lava);
            }
        }
        let bright = Renderer::default().paint(&world);
        assert_eq!(bright.resolution(), [160, 100]);
        assert!(brightness(&bright, 80, 70) > brightness(&dark, 80, 70) + 40, "the air above glows");
        assert_eq!(brightness(&bright, 2, 5), brightness(&dark, 2, 5), "far away it stays dark");
    }

    #[test]
    fn the_blur_keeps_the_amount_of_light() {
        let mut from = vec![[0.0; 3]; 40 * 30];
        from[15 * 40 + 20] = [225.0; 3];
        let mut to = from.clone();
        blur(&from, &mut to, 40, 30, 1, 40);
        let sum: f32 = to.iter().map(|cell| cell[0]).sum();
        assert!((sum - 225.0).abs() < 0.1, "{sum}");
        assert!((to[15 * 40 + 20][0] - 15.0).abs() < 0.01);
    }
}
