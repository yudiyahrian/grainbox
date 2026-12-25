//! Ready-made contents for the box. They fit every size.

use crate::material::Material::{self, *};
use crate::world::{Gravity, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Volcano,
    Hourglass,
    Garden,
    PowderKeg,
    Empty,
}

impl Scene {
    pub const ALL: [Self; 5] = [Self::Volcano, Self::Hourglass, Self::Garden, Self::PowderKeg, Self::Empty];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Volcano => "Volcano",
            Self::Hourglass => "Hourglass",
            Self::Garden => "Garden",
            Self::PowderKeg => "Powder keg",
            Self::Empty => "Empty",
        }
    }

    /// One sentence about what to try.
    pub const fn hint(self) -> &'static str {
        match self {
            Self::Volcano => "The lava is on its way to the sea. Can you save the trees?",
            Self::Hourglass => "Press Flip when the sand has run through.",
            Self::Garden => "Drop a few seeds where it is wet.",
            Self::PowderKeg => "Everything is ready. Only the fire is missing.",
            Self::Empty => "Pick a jar and pour.",
        }
    }

    /// Empties the world and builds the scene.
    pub fn build(self, world: &mut World) {
        world.clear();
        world.set_gravity(Gravity::Down);
        match self {
            Self::Volcano => volcano(world),
            Self::Hourglass => hourglass(world),
            Self::Garden => garden(world),
            Self::PowderKeg => powder_keg(world),
            Self::Empty => {}
        }
    }
}

/// A pencil for a world whose size nobody knows in advance. Everything outside is ignored.
struct Pen<'w> {
    world: &'w mut World,
    /// The length that everything else is measured in.
    unit: f32,
}

impl Pen<'_> {
    fn width(&self) -> f32 {
        self.world.width() as f32
    }

    fn height(&self) -> f32 {
        self.world.height() as f32
    }

    /// Puts something everywhere the function says so. It gets the place, counted from the left and
    /// from the ground.
    fn each(&mut self, what: impl Fn(f32, f32) -> Option<Material>) {
        let height = self.world.height();
        for y in 0..height {
            for x in 0..self.world.width() {
                if let Some(kind) = what(x as f32, (height - 1 - y) as f32) {
                    self.world.set(x, y, kind);
                }
            }
        }
    }

    fn slab(&mut self, left: f32, bottom: f32, width: f32, height: f32, kind: Material) {
        let (left, bottom) = (left.round(), bottom.round());
        let (width, height) = (width.max(1.0).round(), height.max(1.0).round());
        self.each(|x, y| (x >= left && x < left + width && y >= bottom && y < bottom + height).then_some(kind));
    }

    /// A row of taps that already run.
    fn spring(&mut self, center: f32, bottom: f32, width: f32, copies: Material) {
        let y = self.world.height() - 1 - (bottom as usize).min(self.world.height() - 1);
        let (from, to) = ((center - width / 2.0).max(0.0) as usize, (center + width / 2.0) as usize);
        for x in from..=to.min(self.world.width() - 1) {
            self.world.set_tap(x, y, copies);
        }
    }

    fn blob(&mut self, center_x: f32, center_y: f32, radius: f32, kind: Material) {
        self.each(|x, y| {
            let angle = (y - center_y).atan2(x - center_x);
            let bumps = 1.0 + 0.09 * (angle * 7.0 + 1.0).sin() + 0.06 * (angle * 3.0 + center_x).sin();
            ((x - center_x).hypot((y - center_y) * 1.15) <= radius * bumps).then_some(kind)
        });
    }

    fn tree(&mut self, x: f32, ground: f32, size: f32) {
        let trunk = (size * 0.16).max(2.0);
        self.blob(x, ground + size * 1.15, size * 0.55, Plant);
        self.slab(x - trunk / 2.0, ground - 2.0, trunk, size * 0.95, Wood);
    }
}

fn pen(world: &mut World) -> Pen<'_> {
    let unit = (world.width() as f32 / 100.0).min(world.height() as f32 / 55.0);
    Pen { world, unit }
}

fn volcano(world: &mut World) {
    let mut pen = pen(world);
    let (width, height, unit) = (pen.width(), pen.height(), pen.unit);
    let center = width * 0.5;
    let sea = height * 0.17;
    let peak = height * 0.56;
    let spread = width * 0.19;
    let slope = move |x: f32| {
        let away = (x - center).abs() / spread;
        let rock = 1.5 * (x * 0.21).sin() + 1.1 * (x * 0.083 + 2.0).sin();
        peak * (-away.powf(1.45)).exp() + rock + height * 0.03
    };
    let mouth = unit * 3.4;
    let rim = slope(center - mouth).min(slope(center + mouth));
    let floor = rim * 0.45;
    pen.each(|x, y| {
        let inside = (x - center).abs() < mouth * (0.55 + 0.45 * (y - floor) / (rim - floor)) && y > floor;
        if inside {
            (y < rim - unit * 2.0).then_some(Lava)
        } else if y < slope(x) {
            Some(Stone)
        } else {
            (y < sea).then_some(Water)
        }
    });
    // Two springs just under the rim fill the mouth until it runs over.
    for side in [-1.0, 1.0] {
        pen.spring(center + side * mouth, slope(center + side * mouth) - 1.0, unit * 0.6, Lava);
    }
    for (away, size) in [(-0.27, 7.0), (-0.21, 8.5), (-0.155, 6.5), (0.15, 6.0), (0.2, 8.5), (0.265, 7.5)] {
        let x = center + away * width;
        let ground = slope(x);
        if ground > sea {
            pen.tree(x, ground, size * unit);
        }
    }
}

fn hourglass(world: &mut World) {
    let mut pen = pen(world);
    let (width, height, unit) = (pen.width(), pen.height(), pen.unit);
    let (center, middle) = (width / 2.0, height / 2.0);
    let half = height * 0.45;
    let widest = (height * 0.36).min(width * 0.42);
    let neck = (unit * 0.75).max(2.6);
    let wall = (unit * 1.1).max(2.0);
    // Sand slides on anything steeper than 45 degrees, so the glass is nowhere flatter than that.
    let inner = move |y: f32| {
        let bulb = widest - neck;
        neck + bulb * ((y - middle).abs() * 0.93 / bulb).tanh()
    };
    pen.each(|x, y| {
        let (away, up) = ((x - center).abs(), (y - middle).abs());
        if up > half + wall * 1.6 || away > widest + wall * 3.0 {
            return None;
        }
        if up > half {
            return Some(Wood);
        }
        let inside = inner(y);
        if away < inside {
            let full = y > middle + half * 0.12 && y < middle + half * 0.86;
            return full.then_some(Sand);
        }
        (away < inside + wall).then_some(Stone)
    });
}

fn garden(world: &mut World) {
    let mut pen = pen(world);
    let (width, height, unit) = (pen.width(), pen.height(), pen.unit);
    // Three islands float above a lake. The water runs from one to the next.
    for (center, top, reach) in [(0.2, 0.69, 0.19), (0.51, 0.49, 0.17), (0.82, 0.33, 0.15)] {
        let (center, top, reach) = (center * width, top * height, reach * width);
        let depth = reach.min(height * 0.17);
        pen.each(|x, y| {
            let t = (x - center) / reach;
            if t.abs() >= 1.0 {
                return None;
            }
            let round = (1.0 - t * t).sqrt();
            let bottom = top - depth * round.powf(1.3) - 1.2 * (x * 0.37).sin() - unit;
            // The left rim is higher, so everything runs over on the right.
            let edge = top + if t < -0.8 { unit * 3.4 } else { 0.0 };
            if y < bottom || y >= edge {
                None
            } else if y > top - unit * 4.5 * round && t.abs() < 0.93 {
                (y < top - unit * 1.4).then_some(Sand)
            } else {
                Some(Stone)
            }
        });
        for (away, seeds) in [(-0.45, 1.3), (0.05, 1.6), (0.5, 1.2)] {
            pen.blob(center + away * reach, top - unit * 0.4, unit * 0.5 * seeds, Seed);
        }
    }
    let lake = height * 0.07;
    pen.each(|x, y| {
        let shore = lake * (0.75 + 1.1 * ((x / width - 0.45).abs() * 2.0).powi(2)) + 1.5 * (x * 0.05).sin();
        if y < shore - unit * 1.5 {
            Some(Stone)
        } else if y < shore {
            Some(Sand)
        } else {
            (y < lake).then_some(Water)
        }
    });
    for x in [0.06, 0.13, 0.55] {
        pen.blob(x * width, height * 0.2, unit * 0.6, Seed);
    }
    let (spring, above) = (width * 0.07, height * 0.9);
    pen.blob(spring, above + unit * 1.4, unit * 2.6, Stone);
    pen.spring(spring, above - unit * 1.5, unit, Water);
}

fn powder_keg(world: &mut World) {
    let mut pen = pen(world);
    let (width, height, unit) = (pen.width(), pen.height(), pen.unit);
    let ground = height * 0.1;
    pen.slab(0.0, 0.0, width, ground, Stone);
    // A stack of crates, some full of powder and one full of oil.
    let side = unit * 9.0;
    let mut crate_at = |x: f32, y: f32, kind: Material| {
        pen.slab(x, y, side, side, Wood);
        pen.slab(x + unit, y + unit, side - 2.0 * unit, side - 2.0 * unit, kind);
    };
    let left = width * 0.5 - side * 1.5;
    for (column, row, kind) in [
        (0.0, 0.0, Gunpowder),
        (1.0, 0.0, Oil),
        (2.0, 0.0, Gunpowder),
        (0.5, 1.0, Sand),
        (1.5, 1.0, Gunpowder),
        (1.0, 2.0, Water),
    ] {
        crate_at(left + column * side, ground + row * side, kind);
    }
    // A trail of powder to each side, and a hut that will not survive this.
    let trail = (left - unit * 16.0).max(0.0);
    pen.slab(trail, ground, left - trail, unit * 0.8, Gunpowder);
    let hut = left + 3.0 * side + unit * 8.0;
    pen.slab(left + 3.0 * side, ground, unit * 8.0, unit * 0.8, Gunpowder);
    pen.slab(hut, ground, unit, unit * 9.0, Wood);
    pen.slab(hut + unit * 13.0, ground, unit, unit * 9.0, Wood);
    pen.each(|x, y| {
        let roof = (x - hut - unit * 7.0).abs() / 1.6 + (y - ground - unit * 9.0);
        (y >= ground + unit * 9.0 && roof < unit * 5.5 && roof > unit * 4.0).then_some(Wood)
    });
    pen.slab(hut + unit * 4.0, ground, unit * 5.0, unit * 2.5, Seed);
    pen.tree(trail * 0.5, ground, unit * 10.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_fits_every_box_and_runs() {
        for (width, height) in [(600, 340), (177, 287), (300, 120), (60, 60)] {
            for scene in Scene::ALL {
                let mut world = World::new(width, height, 1);
                scene.build(&mut world);
                assert_eq!(world.population() > 0, scene != Scene::Empty, "{scene:?} at {width} x {height}");
                for _ in 0..200 {
                    world.advance();
                }
            }
        }
    }

    #[test]
    fn the_hourglass_runs_through_and_back() {
        let mut world = World::new(400, 260, 1);
        Scene::Hourglass.build(&mut world);
        let sand = world.count(Sand);
        assert!(sand > 5000);
        let upper =
            |world: &World| (0..130).map(|y| world.row(y).iter().filter(|g| g.kind == Sand).count()).sum::<usize>();
        assert_eq!(upper(&world), sand);
        let run = |world: &mut World| (0..9000).for_each(|_| world.advance());
        run(&mut world);
        assert_eq!(upper(&world), 0, "all of it is below now");
        world.set_gravity(Gravity::Up);
        run(&mut world);
        assert_eq!(upper(&world), sand, "and back again");
    }

    #[test]
    fn the_powder_keg_needs_only_a_spark() {
        let mut world = World::new(400, 240, 1);
        Scene::PowderKeg.build(&mut world);
        let powder = world.count(Gunpowder);
        for _ in 0..300 {
            world.advance();
        }
        assert_eq!(world.count(Gunpowder), powder, "nothing happens on its own");
        let trail = (0..400).find(|&x| world.grain(x, 215).kind == Gunpowder).expect("a trail of powder");
        world.dab(trail as f32, 213.0, 3.0, Fire);
        for _ in 0..1500 {
            world.advance();
        }
        assert!(world.count(Gunpowder) < powder / 10, "{} of {powder} left", world.count(Gunpowder));
    }

    #[test]
    fn the_garden_grows_on_its_own() {
        let mut world = World::new(400, 240, 1);
        Scene::Garden.build(&mut world);
        for _ in 0..2500 {
            world.advance();
        }
        assert!(world.count(Plant) > 200, "only {} grains of plant", world.count(Plant));
    }
}
