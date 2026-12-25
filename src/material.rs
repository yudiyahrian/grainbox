//! What a grain can be made of, and what is special about it.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Material {
    #[default]
    Air,
    /// The frame around the world. Nothing gets through and nothing destroys it.
    Frame,
    Sand,
    Water,
    Fire,
    Wood,
    Stone,
    Oil,
    Lava,
    Acid,
    Ice,
    Seed,
    Gunpowder,
    /// Copies the first thing that touches it, forever.
    Tap,
    // The rest cannot be picked. It comes into being on its own.
    Plant,
    Ember,
    Smoke,
    Steam,
}

/// How a grain moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Still,
    /// Falls and forms heaps.
    Powder,
    /// Falls and flows sideways, at most this many grains at a time.
    Liquid(u8),
    /// Rises.
    Gas,
}

impl Material {
    /// Everything that can be picked, in the order of the shelf.
    pub const PICKABLE: [Self; 12] = [
        Self::Sand,
        Self::Water,
        Self::Fire,
        Self::Wood,
        Self::Stone,
        Self::Oil,
        Self::Lava,
        Self::Acid,
        Self::Ice,
        Self::Seed,
        Self::Gunpowder,
        Self::Tap,
    ];

    pub const ALL: [Self; 18] = [
        Self::Air,
        Self::Frame,
        Self::Sand,
        Self::Water,
        Self::Fire,
        Self::Wood,
        Self::Stone,
        Self::Oil,
        Self::Lava,
        Self::Acid,
        Self::Ice,
        Self::Seed,
        Self::Gunpowder,
        Self::Tap,
        Self::Plant,
        Self::Ember,
        Self::Smoke,
        Self::Steam,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Air => "Air",
            Self::Frame => "Frame",
            Self::Sand => "Sand",
            Self::Water => "Water",
            Self::Fire => "Fire",
            Self::Wood => "Wood",
            Self::Stone => "Stone",
            Self::Oil => "Oil",
            Self::Lava => "Lava",
            Self::Acid => "Acid",
            Self::Ice => "Ice",
            Self::Seed => "Seed",
            Self::Gunpowder => "Powder",
            Self::Tap => "Tap",
            Self::Plant => "Plant",
            Self::Ember => "Ember",
            Self::Smoke => "Smoke",
            Self::Steam => "Steam",
        }
    }

    /// One sentence for the person at the box.
    pub const fn about(self) -> &'static str {
        match self {
            Self::Sand => "Trickles down and piles up.",
            Self::Water => "Flows, puts out fire and wakes up seeds.",
            Self::Fire => "Climbs, and lights whatever can burn.",
            Self::Wood => "Stays where you put it, until it burns.",
            Self::Stone => "Holds everything. Only acid gets through.",
            Self::Oil => "Floats on water and burns.",
            Self::Lava => "Slow and hot. Turns to stone in water.",
            Self::Acid => "Eats its way through almost anything.",
            Self::Ice => "Melts next to something hot.",
            Self::Seed => "Give it water and it grows.",
            Self::Gunpowder => "Keep it away from fire. Or don't.",
            Self::Tap => "Copies the first thing that touches it, forever.",
            _ => "",
        }
    }

    pub const fn motion(self) -> Motion {
        match self {
            Self::Sand | Self::Seed | Self::Gunpowder => Motion::Powder,
            Self::Water => Motion::Liquid(6),
            Self::Acid => Motion::Liquid(5),
            Self::Oil => Motion::Liquid(4),
            Self::Lava => Motion::Liquid(1),
            Self::Fire | Self::Smoke | Self::Steam => Motion::Gas,
            _ => Motion::Still,
        }
    }

    /// Heavier things sink through lighter ones, if both can move.
    pub const fn density(self) -> u8 {
        match self {
            Self::Air => 10,
            Self::Fire | Self::Smoke | Self::Steam => 5,
            Self::Oil => 80,
            Self::Water => 100,
            Self::Acid => 105,
            Self::Seed => 110,
            Self::Gunpowder => 130,
            Self::Sand => 160,
            Self::Lava => 220,
            _ => 255,
        }
    }

    pub const fn is_liquid(self) -> bool {
        matches!(self.motion(), Motion::Liquid(_))
    }

    pub const fn is_gas(self) -> bool {
        matches!(self.motion(), Motion::Gas)
    }

    /// Whether other things can push into this place without destroying anything solid.
    pub const fn gives_way(self) -> bool {
        matches!(self, Self::Air) || self.is_gas()
    }

    pub const fn is_hot(self) -> bool {
        matches!(self, Self::Fire | Self::Ember | Self::Lava)
    }

    /// The chance to catch fire from one hot neighbor, in 1 of 1000 per step.
    pub const fn burns(self) -> u32 {
        match self {
            Self::Wood => 30,
            Self::Plant => 90,
            Self::Seed => 60,
            Self::Oil => 130,
            Self::Gunpowder => 800,
            _ => 0,
        }
    }

    /// Whether acid can eat it.
    pub const fn dissolves(self) -> bool {
        !matches!(self, Self::Air | Self::Frame | Self::Acid | Self::Fire | Self::Smoke | Self::Steam | Self::Tap)
    }
}
