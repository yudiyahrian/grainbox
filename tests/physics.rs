//! The rules of the box, checked from the outside.

use grainbox::material::{Material, Material::*};
use grainbox::world::{Gravity, World};

fn run(world: &mut World, steps: usize) {
    for _ in 0..steps {
        world.advance();
    }
}

fn fill(world: &mut World, x: std::ops::Range<usize>, y: std::ops::Range<usize>, kind: Material) {
    for y in y {
        for x in x.clone() {
            world.set(x, y, kind);
        }
    }
}

/// A bit of everything, so that all rules get something to do.
fn chaos(seed: u64) -> World {
    let mut world = World::new(90, 70, seed);
    fill(&mut world, 10..40, 50..54, Wood);
    fill(&mut world, 50..80, 40..43, Stone);
    fill(&mut world, 0..90, 62..70, Water);
    fill(&mut world, 12..38, 40..50, Sand);
    fill(&mut world, 52..60, 30..40, Gunpowder);
    fill(&mut world, 62..70, 28..40, Oil);
    fill(&mut world, 72..78, 30..40, Lava);
    fill(&mut world, 20..30, 10..14, Acid);
    fill(&mut world, 2..8, 30..40, Ice);
    fill(&mut world, 40..50, 5..9, Seed);
    fill(&mut world, 84..86, 5..9, Tap);
    fill(&mut world, 84..86, 9..10, Water);
    fill(&mut world, 30..34, 47..50, Fire);
    world
}

#[test]
fn sand_piles_up_and_none_of_it_gets_lost() {
    let mut world = World::new(101, 80, 1);
    fill(&mut world, 45..56, 0..40, Sand);
    let grains = world.count(Sand);
    run(&mut world, 600);
    assert_eq!(world.count(Sand), grains);
    let height = |x: usize| (0..80).filter(|&y| world.grain(x, y).kind == Sand).count();
    assert!(height(50) > height(38) && height(38) > height(20), "a heap is highest in the middle");
    assert_eq!(world.work().awake, 0, "a heap that rests costs nothing");
}

#[test]
fn a_single_grain_falls_whenever_it_is_dropped() {
    let mut world = World::new(40, 40, 1);
    for n in 0..20 {
        world.set(n, 0, Sand);
        world.advance();
    }
    run(&mut world, 100);
    assert_eq!((0..40).filter(|&x| world.grain(x, 39).kind == Sand).count(), 20);
}

#[test]
fn water_finds_its_level_and_comes_to_rest() {
    let mut world = World::new(120, 60, 2);
    fill(&mut world, 0..20, 0..60, Water);
    run(&mut world, 1500);
    assert_eq!(world.count(Water), 20 * 60);
    let depth: Vec<_> = (0..120).map(|x| (0..60).filter(|&y| world.grain(x, y).kind == Water).count()).collect();
    let (low, high) = (depth.iter().min().unwrap(), depth.iter().max().unwrap());
    assert!(high - low <= 2, "the surface is flat: {low} to {high}");
    run(&mut world, 200);
    assert_eq!(world.work().awake, 0, "still water sleeps");
}

#[test]
fn liquids_sort_themselves_by_weight() {
    let mut world = World::new(30, 60, 3);
    fill(&mut world, 0..30, 40..50, Oil);
    fill(&mut world, 0..30, 30..40, Water);
    fill(&mut world, 0..30, 20..30, Sand);
    run(&mut world, 1500);
    let mean = |kind: Material| {
        let rows: Vec<_> = (0..60 * 30).filter(|n| world.grain(n % 30, n / 30).kind == kind).map(|n| n / 30).collect();
        rows.iter().sum::<usize>() as f32 / rows.len() as f32
    };
    assert!(mean(Sand) > mean(Water) + 5.0, "sand below water: {} {}", mean(Sand), mean(Water));
    assert!(mean(Water) > mean(Oil) + 5.0, "water below oil: {} {}", mean(Water), mean(Oil));
}

#[test]
fn everything_falls_the_way_the_box_is_turned() {
    for gravity in Gravity::ALL {
        let mut world = World::new(64, 64, 4);
        fill(&mut world, 24..40, 24..40, Sand);
        world.set_gravity(gravity);
        run(&mut world, 400);
        let (dx, dy) = gravity.vector();
        let ahead = (0..64 * 64)
            .filter(|n| world.grain(n % 64, n / 64).kind == Sand)
            .filter(|n| (n % 64) as isize * dx + (n / 64) as isize * dy > if dx + dy > 0 { 32 } else { -32 })
            .count();
        assert_eq!(ahead, 256, "{gravity:?}");
    }
}

#[test]
fn fire_burns_wood_and_water_puts_it_out() {
    let mut dry = World::new(60, 40, 5);
    fill(&mut dry, 10..50, 30..34, Wood);
    fill(&mut dry, 10..13, 28..30, Fire);
    run(&mut dry, 4000);
    assert!(dry.count(Wood) < 20, "it burns down: {} left", dry.count(Wood));
    assert_eq!(dry.count(Fire) + dry.count(Ember) + dry.count(Smoke), 0, "and then the fire is out");

    let mut wet = World::new(60, 40, 5);
    fill(&mut wet, 10..50, 30..34, Wood);
    fill(&mut wet, 0..60, 20..30, Water);
    fill(&mut wet, 10..13, 28..30, Fire);
    run(&mut wet, 4000);
    assert_eq!(wet.count(Wood), 160, "wet wood survives");
}

#[test]
fn lava_and_water_make_stone() {
    let mut world = World::new(40, 40, 6);
    fill(&mut world, 0..40, 30..40, Water);
    fill(&mut world, 15..25, 5..10, Lava);
    run(&mut world, 1500);
    assert!(world.count(Stone) > 20);
    assert!(world.count(Lava) < 25, "only what is locked in by its own crust stays hot");
    assert!(world.count(Water) < 400);
}

#[test]
fn seeds_need_water() {
    let grown = |wet: bool| {
        let mut world = World::new(60, 80, 7);
        fill(&mut world, 0..60, 70..80, Sand);
        fill(&mut world, 28..32, 60..62, Seed);
        if wet {
            fill(&mut world, 20..40, 50..56, Water);
        }
        run(&mut world, 1500);
        world.count(Plant)
    };
    assert_eq!(grown(false), 0);
    assert!(grown(true) > 60, "only {} grains of plant", grown(true));
}

#[test]
fn an_explosion_throws_sand_but_keeps_every_grain() {
    let mut world = World::new(120, 90, 8);
    fill(&mut world, 0..120, 70..90, Sand);
    fill(&mut world, 55..65, 74..80, Gunpowder);
    run(&mut world, 60);
    fill(&mut world, 58..62, 72..74, Fire);
    let sand = world.count(Sand);
    let mut most = 0;
    for _ in 0..300 {
        world.advance();
        most = most.max(world.flying().len());
    }
    assert!(most > 100, "only {most} grains were in the air");
    assert!(world.count(Gunpowder) < 6, "nearly all of the powder burns");
    run(&mut world, 2000);
    assert_eq!(world.flying().len(), 0, "everything comes down again");
    assert_eq!(world.count(Sand), sand);
}

#[test]
fn a_tap_never_runs_dry() {
    let mut world = World::new(40, 40, 9);
    world.set(20, 5, Tap);
    world.set(20, 4, Water);
    run(&mut world, 2000);
    assert!(world.count(Water) > 800);
}

/// The most important promise: skipping the sleeping chunks must not change anything.
#[test]
fn sleeping_changes_nothing() {
    for seed in 0..6 {
        let mut fast = chaos(seed);
        let mut slow = chaos(seed);
        slow.never_sleep = true;
        for step in 0..1200 {
            if step == 500 {
                fast.set_gravity(Gravity::Left);
                slow.set_gravity(Gravity::Left);
            }
            fast.advance();
            slow.advance();
            for y in 0..fast.height() {
                for x in 0..fast.width() {
                    let (a, b) = (fast.grain(x, y), slow.grain(x, y));
                    assert_eq!(
                        (a.kind, a.life, a.shade),
                        (b.kind, b.life, b.shade),
                        "seed {seed}, step {step}, at {x}, {y}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_same_seed_gives_the_same_world() {
    let (mut a, mut b, mut other) = (chaos(3), chaos(3), chaos(4));
    for world in [&mut a, &mut b, &mut other] {
        run(world, 700);
    }
    let rows = |world: &World| (0..world.height()).flat_map(|y| world.row(y).to_vec()).collect::<Vec<_>>();
    assert!(rows(&a) == rows(&b));
    assert!(rows(&a) != rows(&other));
}

/// Tiny boxes, so that everything happens at the edge.
#[test]
fn nothing_breaks_at_the_edge() {
    for seed in 0..150 {
        let mut world = World::new(18, 14, seed);
        let mut dice = seed;
        let mut roll = |sides: usize| {
            dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (dice >> 33) as usize % sides
        };
        for turn in 0..16 {
            for _ in 0..25 {
                let kind = [Seed, Water, Material::PICKABLE[roll(Material::PICKABLE.len())]][roll(3)];
                world.set(roll(18), roll(14), kind);
            }
            world.set_gravity([Gravity::Down, Gravity::Left, Gravity::Up, Gravity::Right][turn % 4]);
            run(&mut world, 60);
        }
        assert!(world.population() <= 18 * 14);
    }
}
