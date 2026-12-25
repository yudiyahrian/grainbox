//! The world: a grid of grains, and the rules that move them.
//!
//! Every step looks at each grain once, from the ground up. Two ideas make that fast:
//!
//! * **Chunks sleep.** The world is cut into squares of 16 x 16 grains. A chunk in which nothing
//!   changed, and next to which nothing changed, is skipped until something happens there.
//! * **The frame is part of the grid.** One row of [`Material::Frame`] runs around the world, so
//!   looking at a neighbor never needs a check whether it exists.
//!
//! Chance comes from a hash of the step and the place, not from a generator with a state. That is
//! why a sleeping chunk cannot change what happens elsewhere, and there is a test for it.

use crate::material::{Material, Motion};

pub const CHUNK: usize = 16;

/// The most a grain can fall in one step.
const TOP_SPEED: u8 = 7;
/// How far a liquid can run sideways after it fell, until it comes to rest.
const PUSH: u8 = 60;

/// Plants with this shade or more are blossoms.
pub const BLOSSOM: u8 = 240;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grain {
    pub kind: Material,
    /// A number that stays with the grain. It gives every grain of sand its own color.
    pub shade: u8,
    /// Fire, smoke, embers: the time that is left. Liquids: the push that is left. Plants: how much
    /// they still grow. Taps: what they copy.
    pub life: u8,
    /// Bits 0 to 2: the speed. Bit 3: a liquid that runs to the other side. Bits 6 and 7: the last
    /// step in which it had its turn, modulo 4, so that nothing moves twice in one step.
    motion: u8,
}

const SPEED: u8 = 0b0000_0111;
const LEFTWARD: u8 = 0b0000_1000;
const TURN: u8 = 0b1100_0000;

/// A grain that was thrown into the air. It flies on its own until it hits something.
#[derive(Clone, Copy, Debug)]
pub struct Flying {
    pub x: f32,
    pub y: f32,
    speed_x: f32,
    speed_y: f32,
    pub grain: Grain,
}

/// Where things fall to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gravity {
    #[default]
    Down,
    Left,
    Up,
    Right,
}

impl Gravity {
    pub const ALL: [Self; 4] = [Self::Down, Self::Left, Self::Up, Self::Right];

    /// The direction as a step to the right and a step down.
    pub const fn vector(self) -> (isize, isize) {
        match self {
            Self::Down => (0, 1),
            Self::Left => (-1, 0),
            Self::Up => (0, -1),
            Self::Right => (1, 0),
        }
    }

    pub const fn opposite(self) -> Self {
        match self {
            Self::Down => Self::Up,
            Self::Left => Self::Right,
            Self::Up => Self::Down,
            Self::Right => Self::Left,
        }
    }
}

/// How much work the last step was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    pub chunks: usize,
    pub awake: usize,
}

#[derive(Clone)]
pub struct World {
    width: usize,
    height: usize,
    /// Grains per row in memory, with the frame. A power of two: 1 << `shift`.
    stride: usize,
    shift: u32,
    grains: Vec<Grain>,
    flying: Vec<Flying>,
    gravity: Gravity,
    chunk_columns: usize,
    chunk_rows: usize,
    awake: Vec<bool>,
    awake_next: Vec<bool>,
    step: u64,
    seed: u64,
    /// Turns the sleeping off. The tests use it to compare both ways.
    pub never_sleep: bool,
}

impl World {
    pub fn new(width: usize, height: usize, seed: u64) -> Self {
        assert!(width > 0 && height > 0);
        let stride = (width + 2).next_power_of_two();
        let rows = height + 2;
        let mut grains = vec![Grain::default(); stride * rows];
        for y in 0..rows {
            for x in 0..stride {
                if x == 0 || y == 0 || x > width || y > height {
                    grains[y * stride + x].kind = Material::Frame;
                }
            }
        }
        let chunk_columns = (width + 2).div_ceil(CHUNK);
        let chunk_rows = rows.div_ceil(CHUNK);
        Self {
            width,
            height,
            stride,
            shift: stride.trailing_zeros(),
            grains,
            flying: Vec::new(),
            gravity: Gravity::Down,
            chunk_columns,
            chunk_rows,
            awake: vec![true; chunk_columns * chunk_rows],
            awake_next: vec![true; chunk_columns * chunk_rows],
            step: 0,
            seed,
            never_sleep: false,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn steps(&self) -> u64 {
        self.step
    }

    pub fn gravity(&self) -> Gravity {
        self.gravity
    }

    /// Turns the box. Everything wakes up.
    pub fn set_gravity(&mut self, gravity: Gravity) {
        if gravity != self.gravity {
            self.gravity = gravity;
            self.wake_all();
        }
    }

    fn place(&self, x: usize, y: usize) -> usize {
        debug_assert!(x < self.width && y < self.height);
        (y + 1) * self.stride + x + 1
    }

    pub fn grain(&self, x: usize, y: usize) -> Grain {
        self.grains[self.place(x, y)]
    }

    /// One row of grains, without the frame.
    pub fn row(&self, y: usize) -> &[Grain] {
        let start = self.place(0, y);
        &self.grains[start..start + self.width]
    }

    pub fn flying(&self) -> &[Flying] {
        &self.flying
    }

    pub fn count(&self, kind: Material) -> usize {
        self.grains.iter().filter(|grain| grain.kind == kind).count()
            + self.flying.iter().filter(|flying| flying.grain.kind == kind).count()
    }

    /// Everything that is not air.
    pub fn population(&self) -> usize {
        let filled = (0..self.height).map(|y| self.row(y).iter().filter(|g| g.kind != Material::Air).count());
        filled.sum::<usize>() + self.flying.len()
    }

    /// The chunks that will be looked at in the next step, as left, top, right and bottom.
    pub fn awake_chunks(&self) -> impl Iterator<Item = [usize; 4]> + '_ {
        (0..self.awake_next.len()).filter(|&chunk| self.awake_next[chunk]).map(|chunk| {
            let (column, row) = (chunk % self.chunk_columns, chunk / self.chunk_columns);
            let edge = |at: usize, most: usize| (at * CHUNK).saturating_sub(1).min(most);
            [edge(column, self.width), edge(row, self.height), edge(column + 1, self.width), edge(row + 1, self.height)]
        })
    }

    pub fn work(&self) -> Work {
        Work { chunks: self.awake.len(), awake: self.awake.iter().filter(|&&awake| awake).count() }
    }

    /// Puts a new grain somewhere. The frame cannot be replaced, because it cannot be addressed.
    pub fn set(&mut self, x: usize, y: usize, kind: Material) {
        let place = self.place(x, y);
        self.wake(place);
        self.grains[place] = self.fresh(kind, self.chance(place, 7));
    }

    /// Puts a tap somewhere that already knows what it copies.
    pub fn set_tap(&mut self, x: usize, y: usize, copies: Material) {
        self.set(x, y, Material::Tap);
        let place = self.place(x, y);
        self.grains[place].life = copies as u8;
    }

    pub fn clear(&mut self) {
        for y in 0..self.height {
            let start = self.place(0, y);
            self.grains[start..start + self.width].fill(Grain::default());
        }
        self.flying.clear();
        self.wake_all();
    }

    /// Draws a round dab. Loose things are sprinkled, solid things are filled in.
    pub fn dab(&mut self, center_x: f32, center_y: f32, radius: f32, kind: Material) {
        let solid = matches!(kind.motion(), Motion::Still);
        let salt = self.step ^ (center_x.to_bits() as u64) << 20 ^ (center_y.to_bits() as u64);
        let reach = radius.ceil() as isize;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let (x, y) = (center_x as isize + dx, center_y as isize + dy);
                let inside = x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height;
                if !inside || (dx * dx + dy * dy) as f32 > radius * radius + 0.5 {
                    continue;
                }
                let place = self.place(x as usize, y as usize);
                let there = self.grains[place].kind;
                let wanted = match kind {
                    Material::Air => true,
                    // Fire can be held to something that burns.
                    Material::Fire => there == Material::Air || there.burns() > 0,
                    _ if solid => there != kind,
                    _ => there.gives_way(),
                };
                if wanted && (solid || hash(self.seed ^ salt, place as u64) % 100 < 38) {
                    if kind == Material::Fire && there.burns() > 0 {
                        self.ignite(place);
                    } else {
                        self.set(x as usize, y as usize, kind);
                    }
                }
            }
        }
    }

    /// A new grain. It counts as moved in this step.
    fn fresh(&self, kind: Material, chance: u32) -> Grain {
        let shade = (chance >> 8) as u8;
        let shade = if kind == Material::Plant { shade % BLOSSOM } else { shade };
        let life = match kind {
            Material::Fire => 24 + (chance % 40) as u8,
            Material::Smoke => 90 + (chance % 90) as u8,
            Material::Steam => 120 + (chance % 100) as u8,
            Material::Ember => 90 + (chance % 140) as u8,
            Material::Water | Material::Oil | Material::Acid | Material::Lava => PUSH,
            _ => 0,
        };
        let direction = if chance & 1 == 0 { LEFTWARD } else { 0 };
        Grain { kind, shade, life, motion: direction | Self::turn(self.step) }
    }

    /// A random number for one place in this step. `salt` gives different numbers for different
    /// questions.
    fn chance(&self, place: usize, salt: u64) -> u32 {
        (hash(self.seed ^ (self.step << 3 | salt), place as u64) >> 16) as u32
    }

    /// Makes sure that this place and everything next to it is looked at. Has to come before the
    /// change, because waking up touches the marks of the grains.
    fn wake(&mut self, place: usize) {
        let (x, y) = (place & (self.stride - 1), place >> self.shift);
        let chunk = y / CHUNK * self.chunk_columns + x / CHUNK;
        self.rouse(chunk);
        let (left, right) = (x % CHUNK == 0 && x > 0, x % CHUNK == CHUNK - 1 && x < self.width + 1);
        let (top, bottom) = (y % CHUNK == 0 && y > 0, y % CHUNK == CHUNK - 1 && y < self.height + 1);
        if !(left || right || top || bottom) {
            return;
        }
        for (there, row) in
            [(top, chunk.wrapping_sub(self.chunk_columns)), (true, chunk), (bottom, chunk + self.chunk_columns)]
        {
            if there {
                self.rouse(row);
                if left {
                    self.rouse(row - 1);
                }
                if right {
                    self.rouse(row + 1);
                }
            }
        }
    }

    /// Wakes a chunk for the rest of this step and for the next one.
    fn rouse(&mut self, chunk: usize) {
        self.awake_next[chunk] = true;
        if self.awake[chunk] {
            return;
        }
        self.awake[chunk] = true;
        // Nobody kept the marks up to date while the chunk was asleep. Pretend that everyone had a
        // turn in the last step.
        let turn = Self::turn(self.step.wrapping_sub(1));
        let (left, top) = (chunk % self.chunk_columns * CHUNK, chunk / self.chunk_columns * CHUNK);
        for y in top..(top + CHUNK).min(self.height + 2) {
            let row = y * self.stride + left;
            for grain in &mut self.grains[row..row + CHUNK.min(self.stride - left)] {
                grain.motion = grain.motion & !TURN | turn;
            }
        }
    }

    fn wake_all(&mut self) {
        for chunk in 0..self.awake.len() {
            self.rouse(chunk);
        }
    }

    fn turn(step: u64) -> u8 {
        (step as u8 & 3) << 6
    }

    fn put(&mut self, place: usize, kind: Material) {
        self.wake(place);
        self.grains[place] = self.fresh(kind, self.chance(place, 6));
    }

    fn swap(&mut self, a: usize, b: usize) {
        self.wake(a);
        self.wake(b);
        self.grains.swap(a, b);
    }

    /// Moves everything on by one step.
    pub fn advance(&mut self) {
        self.step += 1;
        if self.never_sleep {
            self.wake_all();
        }
        std::mem::swap(&mut self.awake, &mut self.awake_next);
        self.awake_next.fill(false);

        let stride = self.stride as isize;
        let (dx, dy) = self.gravity.vector();
        let down = dx + dy * stride;
        let side = dy + dx * stride;
        let from_left = self.step & 2 == 0;
        let rows = self.height + 2;

        // The ground comes first, so that a falling column moves as one.
        if dy != 0 {
            for n in 0..rows {
                let y = if dy > 0 { rows - 1 - n } else { n };
                for m in 0..self.chunk_columns {
                    let column = if from_left { m } else { self.chunk_columns - 1 - m };
                    if !self.awake[y / CHUNK * self.chunk_columns + column] {
                        continue;
                    }
                    let (start, end) = (column * CHUNK, ((column + 1) * CHUNK).min(self.width + 2));
                    for k in 0..end - start {
                        let x = if from_left { start + k } else { end - 1 - k };
                        self.update(y * self.stride + x, down, side);
                    }
                }
            }
        } else {
            for n in 0..self.width + 2 {
                let x = if dx > 0 { self.width + 1 - n } else { n };
                for m in 0..self.chunk_rows {
                    let row = if from_left { m } else { self.chunk_rows - 1 - m };
                    if !self.awake[row * self.chunk_columns + x / CHUNK] {
                        continue;
                    }
                    let (start, end) = (row * CHUNK, ((row + 1) * CHUNK).min(rows));
                    for k in 0..end - start {
                        let y = if from_left { start + k } else { end - 1 - k };
                        self.update(y * self.stride + x, down, side);
                    }
                }
            }
        }
        self.fly();
    }

    fn update(&mut self, place: usize, down: isize, side: isize) {
        let grain = self.grains[place];
        if matches!(grain.kind, Material::Air | Material::Frame | Material::Stone) {
            return;
        }
        let turn = Self::turn(self.step);
        if grain.motion & TURN == turn {
            return;
        }
        self.grains[place].motion = grain.motion & !TURN | turn;
        if !self.react(place, down) {
            return;
        }
        match grain.kind.motion() {
            Motion::Still => {}
            Motion::Powder => self.fall(place, down, side, None),
            Motion::Liquid(reach) => self.fall(place, down, side, Some(reach)),
            Motion::Gas => self.rise(place, down, side),
        }
    }

    /// Whether the grain at `from` can take the place at `to`, by pushing up what is there.
    fn can_enter(&mut self, from: usize, to: usize, salt: u64) -> bool {
        let (me, there) = (self.grains[from].kind, self.grains[to].kind);
        if there == Material::Air {
            return true;
        }
        if me.density() <= there.density() {
            return false;
        }
        // Sinking through a liquid takes longer than falling through air.
        there.is_gas() || (there.is_liquid() && self.happens(from, to, salt, 55))
    }

    /// Rolls the dice for something that is possible. If it does not happen now, it stays possible,
    /// so the grain must not fall asleep.
    fn happens(&mut self, who: usize, place: usize, salt: u64, percent: u32) -> bool {
        let now = self.chance(place, salt) % 100 < percent;
        if !now {
            self.wake(who);
        }
        now
    }

    fn fall(&mut self, mut place: usize, down: isize, side: isize, liquid: Option<u8>) {
        let speed = (self.grains[place].motion & SPEED) + 1;
        let mut fell = 0;
        while fell < speed {
            let below = if liquid.is_some() { self.past_leaves(place, down) } else { place.wrapping_add_signed(down) };
            if !self.can_enter(place, below, 1) {
                break;
            }
            let into_liquid = self.grains[below].kind.is_liquid();
            self.swap(place, below);
            if into_liquid {
                self.splash(place, speed, down);
            }
            place = below;
            fell += 1;
            if into_liquid {
                break;
            }
        }
        let grain = &mut self.grains[place];
        if fell == speed {
            grain.motion = grain.motion & !SPEED | speed.min(TOP_SPEED);
        } else {
            grain.motion &= !SPEED;
        }
        if liquid.is_some() && fell > 0 {
            grain.life = PUSH;
        }
        if fell > 0 {
            return;
        }
        let grain = self.grains[place];

        let first = if self.chance(place, 3) & 1 == 0 { side } else { -side };
        for side in [first, -first] {
            let beside = place.wrapping_add_signed(side);
            let slope = beside.wrapping_add_signed(down);
            let free = self.grains[beside].kind.gives_way() || self.grains[beside].kind.is_liquid();
            if free && self.can_enter(place, slope, 4) {
                // Something hot and thick takes its time.
                if grain.kind == Material::Lava && !self.happens(place, place, 2, 30) {
                    return;
                }
                self.swap(place, slope);
                if liquid.is_some() {
                    self.grains[slope].life = PUSH;
                }
                return;
            }
        }
        if let Some(reach) = liquid
            && grain.life > 0
        {
            let first = if grain.motion & LEFTWARD == 0 { side.abs() } else { -side.abs() };
            if !self.run(place, down, first, reach) {
                self.run(place, down, -first, reach);
            }
        }
    }

    /// Lets a liquid run sideways until it is stopped or finds a place to fall. Returns whether it
    /// moved. A liquid that is stuck keeps its push for later.
    fn run(&mut self, from: usize, down: isize, direction: isize, reach: u8) -> bool {
        let kind = self.grains[from].kind;
        let mut place = from;
        for _ in 0..reach {
            let beside = self.past_leaves(place, direction);
            let there = self.grains[beside].kind;
            let lighter = there.is_liquid() && there.density() < kind.density();
            if !there.gives_way() && !(lighter && self.happens(place, beside, 5, 30)) {
                break;
            }
            if kind == Material::Lava && !self.happens(place, place, 2, 30) {
                break;
            }
            self.swap(place, beside);
            place = beside;
            if self.grains[place.wrapping_add_signed(down)].kind.gives_way() {
                break;
            }
        }
        if place == from {
            return false;
        }
        let toward_left = direction < 0;
        let grain = &mut self.grains[place];
        grain.life -= 1;
        grain.motion = grain.motion & !LEFTWARD | if toward_left { LEFTWARD } else { 0 };
        true
    }

    /// The next place in a direction, for something that seeps through a few leaves.
    fn past_leaves(&mut self, from: usize, step: isize) -> usize {
        let next = from.wrapping_add_signed(step);
        if self.grains[next].kind != Material::Plant {
            return next;
        }
        // This looks further than the chunks wake each other, so the grain has to stay awake.
        self.wake(from);
        let beyond =
            (2..=4).map(|n| from.wrapping_add_signed(n * step)).find(|&at| self.grains[at].kind != Material::Plant);
        beyond.unwrap_or(next)
    }

    fn rise(&mut self, place: usize, down: isize, side: isize) {
        let chance = self.chance(place, 1);
        // Flames cling to what they eat.
        let stride = self.stride as isize;
        let near = [1, -1, stride, -stride].map(|step| self.grains[place.wrapping_add_signed(step)].kind);
        if self.grains[place].kind == Material::Fire
            && chance >> 16 & 7 != 0
            && near.iter().any(|kind| kind.burns() > 0)
        {
            return;
        }
        let drift = match chance % 8 {
            0 | 1 => side,
            2 | 3 => -side,
            _ => 0,
        };
        for to in [drift - down, -down, drift] {
            let to = place.wrapping_add_signed(to);
            let there = self.grains[to].kind;
            let lighter_than = there.is_liquid() && chance >> 8 & 3 == 0;
            if there == Material::Air || lighter_than {
                self.swap(place, to);
                return;
            }
        }
    }

    /// What a grain does to its neighbors, and they to it. Returns whether it still exists.
    fn react(&mut self, place: usize, down: isize) -> bool {
        let stride = self.stride as isize;
        let around = [down, 1, -1, stride, -stride].map(|step| place.wrapping_add_signed(step));
        let grain = self.grains[place];
        match grain.kind {
            Material::Fire | Material::Ember => self.burn(place, grain, around, down),
            Material::Lava => self.glow(place, around),
            Material::Smoke => self.fade(place, grain, Material::Air),
            Material::Steam => {
                let cools = if self.chance(place, 0) % 100 < 45 { Material::Water } else { Material::Air };
                self.fade(place, grain, cools)
            }
            Material::Acid => self.eat(place, around),
            Material::Seed => self.sprout(place, around),
            Material::Plant => {
                self.grow(place, grain, down);
                true
            }
            Material::Tap => {
                self.pour(place, grain, around);
                true
            }
            _ => true,
        }
    }

    fn fade(&mut self, place: usize, grain: Grain, into: Material) -> bool {
        if grain.life == 0 {
            self.put(place, into);
            return false;
        }
        self.grains[place].life = grain.life - 1;
        self.wake(place);
        true
    }

    fn burn(&mut self, place: usize, grain: Grain, around: [usize; 5], down: isize) -> bool {
        for (n, &next) in around[1..].iter().enumerate() {
            let there = self.grains[next].kind;
            match there {
                Material::Water => {
                    self.put(next, Material::Steam);
                    self.put(place, if grain.kind == Material::Ember { Material::Wood } else { Material::Smoke });
                    return false;
                }
                Material::Ice => self.melt(next, 60),
                _ if self.chance(next, n as u64) % 1000 < there.burns() => {
                    self.ignite(next);
                    // It may have blown up, and this grain with it.
                    if self.grains[place].kind != grain.kind {
                        return false;
                    }
                }
                _ => {}
            }
        }
        if grain.kind == Material::Ember && self.chance(place, 5) % 100 < 22 {
            let above = place.wrapping_add_signed(-down);
            for at in [above, around[1], around[2]] {
                if self.grains[at].kind == Material::Air {
                    self.put(at, Material::Fire);
                    break;
                }
            }
        }
        let smokes = self.chance(place, 6) % 100 < 30;
        self.fade(place, grain, if smokes { Material::Smoke } else { Material::Air })
    }

    fn glow(&mut self, place: usize, around: [usize; 5]) -> bool {
        for (n, &next) in around[1..].iter().enumerate() {
            let there = self.grains[next].kind;
            match there {
                Material::Water => {
                    self.put(next, Material::Steam);
                    self.put(place, Material::Stone);
                    return false;
                }
                Material::Ice => {
                    self.wake(place);
                    self.melt(next, 60);
                }
                _ if there.burns() > 0 => {
                    self.wake(place);
                    if self.chance(next, n as u64) % 1000 < there.burns() {
                        self.ignite(next);
                        if self.grains[place].kind != Material::Lava {
                            return false;
                        }
                    }
                }
                _ => {}
            }
        }
        true
    }

    fn melt(&mut self, place: usize, chance: u32) {
        if self.chance(place, 0) % 1000 < chance {
            self.put(place, Material::Water);
        }
    }

    /// Sets something on fire. Gunpowder does not wait.
    fn ignite(&mut self, place: usize) {
        match self.grains[place].kind {
            Material::Wood => self.put(place, Material::Ember),
            Material::Gunpowder => self.explode(place),
            _ => self.put(place, Material::Fire),
        }
    }

    fn eat(&mut self, place: usize, around: [usize; 5]) -> bool {
        for (n, &next) in around[1..].iter().enumerate() {
            let there = self.grains[next].kind;
            if !there.dissolves() {
                continue;
            }
            self.wake(place);
            let chance = self.chance(next, n as u64);
            let speed = if there == Material::Stone { 6 } else { 30 };
            if chance % 1000 < speed {
                self.put(next, Material::Air);
                if chance >> 12 & 1 == 0 {
                    self.put(place, Material::Smoke);
                    return false;
                }
            }
        }
        true
    }

    fn sprout(&mut self, place: usize, around: [usize; 5]) -> bool {
        let Some(&water) = around.iter().find(|&&next| self.grains[next].kind == Material::Water) else { return true };
        self.put(water, Material::Air);
        self.put(place, Material::Plant);
        self.grains[place].life = 34 + (self.chance(place, 2) % 60) as u8;
        false
    }

    /// The tip of a plant climbs away from the ground and leaves the stem behind.
    fn grow(&mut self, place: usize, grain: Grain, down: isize) {
        if grain.life == 0 {
            return;
        }
        self.wake(place);
        let chance = self.chance(place, 0);
        if chance % 100 >= 34 {
            return;
        }
        let side = if down.unsigned_abs() == 1 { self.stride as isize } else { 1 };
        let lean = [0, 0, side, -side][(chance >> 7) as usize % 4];
        let tip = place.wrapping_add_signed(lean - down);
        self.grains[place].life = 0;
        let extend = |world: &mut Self, to: usize, life: u8| {
            if matches!(world.grains[to].kind, Material::Air | Material::Water | Material::Smoke | Material::Steam) {
                world.put(to, Material::Plant);
                world.grains[to].life = life;
                true
            } else {
                false
            }
        };
        let left = grain.life - 1;
        if left == 0 {
            // The end of a twig: one blossom. At the edge of the box it has to stay closer, because
            // behind the frame there is nothing.
            let heart = if self.grains[tip].kind == Material::Frame { place } else { tip };
            for to in
                [0, 1, -1, self.stride as isize, -(self.stride as isize)].map(|step| heart.wrapping_add_signed(step))
            {
                if to != place && extend(self, to, 0) {
                    self.grains[to].shade = BLOSSOM + (grain.shade & 7);
                }
            }
            return;
        }
        // Something is in the way: try around it, or give up after a while.
        if !extend(self, tip, left) && !extend(self, place.wrapping_add_signed(-down), left / 2) {
            self.grains[place].life = left / 2;
        }
        if (chance >> 12) % 100 < 26 {
            let twig = if chance >> 20 & 1 == 0 { side } else { -side };
            extend(self, place.wrapping_add_signed(twig), left / 3);
        }
    }

    fn pour(&mut self, place: usize, grain: Grain, around: [usize; 5]) {
        let copies = Material::ALL[usize::from(grain.life)];
        if copies == Material::Air {
            let first = around[1..].iter().map(|&next| self.grains[next].kind).find(|kind| {
                !matches!(kind, Material::Air | Material::Frame | Material::Tap | Material::Smoke | Material::Stone)
            });
            if let Some(kind) = first {
                self.grains[place].life = kind as u8;
                self.wake(place);
            }
            return;
        }
        self.wake(place);
        for (n, &next) in around[1..].iter().enumerate() {
            if self.grains[next].kind == Material::Air && self.chance(next, n as u64) % 100 < 24 {
                self.put(next, copies);
            }
        }
    }

    /// Burns the powder nearby in one go, and throws around everything else that is loose.
    fn explode(&mut self, center: usize) {
        let (center_x, center_y) = ((center & (self.stride - 1)) as isize, (center >> self.shift) as isize);
        let mut fuel = 0;
        self.each_near(center_x, center_y, 6, |world, place, _| {
            if world.grains[place].kind == Material::Gunpowder {
                world.put(place, Material::Fire);
                fuel += 1;
            }
        });
        let radius = 5 + (f32::sqrt(fuel as f32) * 1.5) as isize;
        self.each_near(center_x, center_y, radius, |world, place, distance| {
            let force = 1.0 - distance / (radius as f32 + 1.0);
            let grain = world.grains[place];
            let chance = world.chance(place, 2);
            match grain.kind {
                Material::Air => {
                    if chance % 100 < 35 {
                        world.put(place, Material::Fire);
                    }
                }
                Material::Wood | Material::Plant | Material::Ice if force > 0.45 => {
                    world.put(place, if chance & 1 == 0 { Material::Ember } else { Material::Smoke });
                }
                Material::Stone if force > 0.6 && chance % 100 < 40 => {
                    world.put(place, Material::Sand);
                    world.throw(place, center_x, center_y, force);
                }
                Material::Sand | Material::Water | Material::Oil | Material::Acid | Material::Lava | Material::Seed
                    if chance % 100 < 80 =>
                {
                    world.throw(place, center_x, center_y, force);
                }
                _ => {}
            }
        });
    }

    fn each_near(
        &mut self,
        center_x: isize,
        center_y: isize,
        radius: isize,
        mut act: impl FnMut(&mut Self, usize, f32),
    ) {
        for y in (center_y - radius).max(1)..=(center_y + radius).min(self.height as isize) {
            for x in (center_x - radius).max(1)..=(center_x + radius).min(self.width as isize) {
                let distance = (((x - center_x).pow(2) + (y - center_y).pow(2)) as f32).sqrt();
                if distance <= radius as f32 {
                    act(self, y as usize * self.stride + x as usize, distance);
                }
            }
        }
    }

    /// Takes a grain out of the grid and sends it flying, away from a center.
    fn throw(&mut self, place: usize, center_x: isize, center_y: isize, force: f32) {
        let (x, y) = ((place & (self.stride - 1)) as f32, (place >> self.shift) as f32);
        let (away_x, away_y) = (x - center_x as f32, y - center_y as f32);
        let length = (away_x * away_x + away_y * away_y).sqrt().max(1.0);
        let chance = self.chance(place, 3);
        let speed = (1.2 + force * 4.0) * (0.6 + (chance % 100) as f32 / 125.0);
        let wobble = ((chance >> 10) % 100) as f32 / 100.0 - 0.5;
        let (dx, dy) = self.gravity.vector();
        self.launch(
            place,
            away_x / length * speed + wobble - dx as f32 * 1.4,
            away_y / length * speed + wobble - dy as f32 * 1.4,
        );
    }

    fn launch(&mut self, place: usize, speed_x: f32, speed_y: f32) {
        let mut grain = self.grains[place];
        grain.motion &= !SPEED;
        let (x, y) = (place & (self.stride - 1), place >> self.shift);
        self.flying.push(Flying { x: x as f32 + 0.5, y: y as f32 + 0.5, speed_x, speed_y, grain });
        self.put(place, Material::Air);
    }

    /// Something fast fell into a liquid, and the liquid moved up to `place`.
    fn splash(&mut self, place: usize, speed: u8, down: isize) {
        let chance = self.chance(place, 0);
        if speed < 4 || chance % 100 >= 30 || !self.grains[place.wrapping_add_signed(-down)].kind.gives_way() {
            return;
        }
        let up = 0.6 + (chance >> 8 & 63) as f32 / 40.0;
        let out = (chance >> 16 & 63) as f32 / 32.0 - 1.0;
        let (dx, dy) = self.gravity.vector();
        self.launch(place, out * dy as f32 - up * dx as f32, out * dx as f32 - up * dy as f32);
    }

    fn fly(&mut self) {
        let (pull_x, pull_y) = self.gravity.vector();
        let mut flying = std::mem::take(&mut self.flying);
        flying.retain_mut(|it| {
            it.speed_x += pull_x as f32 * 0.09;
            it.speed_y += pull_y as f32 * 0.09;
            let steps = it.speed_x.abs().max(it.speed_y.abs()).ceil().max(1.0);
            for _ in 0..steps as usize {
                let (x, y) = (it.x + it.speed_x / steps, it.y + it.speed_y / steps);
                let place = y as usize * self.stride + x as usize;
                if !self.grains[place].kind.gives_way() {
                    return !self.land(*it);
                }
                (it.x, it.y) = (x, y);
            }
            true
        });
        // A landing can throw up new grains, but only between two steps.
        flying.append(&mut self.flying);
        self.flying = flying;
    }

    /// Puts a flying grain back into the grid, next to where it hit something. If that place was
    /// buried in the meantime, it comes out on top.
    fn land(&mut self, it: Flying) -> bool {
        let place = it.y as usize * self.stride + it.x as usize;
        let stride = self.stride as isize;
        let (dx, dy) = self.gravity.vector();
        let up = -(dx + dy * stride);
        let near = [0, up, 1, -1, stride, -stride].map(|step| place.wrapping_add_signed(step));
        let mut above = place;
        while !self.grains[above].kind.gives_way() && self.grains[above].kind != Material::Frame {
            above = above.wrapping_add_signed(up);
        }
        let Some(at) = near.into_iter().chain([above]).find(|&at| self.grains[at].kind.gives_way()) else {
            return false;
        };
        self.wake(at);
        self.grains[at] = it.grain;
        self.grains[at].motion = it.grain.motion & !TURN | Self::turn(self.step);
        true
    }
}

/// Mixes two numbers into one that looks random (the end of MurmurHash3).
fn hash(a: u64, b: u64) -> u64 {
    let mut x = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    x = (x ^ (x >> 33)).wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x = (x ^ (x >> 33)).wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    x ^ (x >> 33)
}
