//! Measures how long one step takes: `cargo run --release --example speed`

use grainbox::material::Material::{self, *};
use grainbox::world::World;
use std::time::Instant;

/// What it is called, and how to build it.
type Scene = (&'static str, fn(&mut World));

fn fill(world: &mut World, x: std::ops::Range<usize>, y: std::ops::Range<usize>, kind: Material) {
    for y in y {
        for x in x.clone() {
            world.set(x, y, kind);
        }
    }
}

fn main() {
    let (width, height) = (600, 340);
    println!("{width} x {height} places");
    let scenes: [Scene; 4] = [
        ("60,000 grains of sand falling", |w| fill(w, 100..500, 0..150, Sand)),
        ("60,000 drops of water running", |w| fill(w, 0..200, 0..300, Water)),
        ("a burning forest", |w| {
            for x in (10..590).step_by(12) {
                fill(w, x..x + 5, 100..340, Wood);
            }
            fill(w, 0..600, 90..98, Fire);
        }),
        ("everything asleep", |w| fill(w, 0..600, 200..340, Sand)),
    ];
    for (name, build) in scenes {
        for never_sleep in [false, true] {
            let mut world = World::new(width, height, 1);
            build(&mut world);
            world.never_sleep = never_sleep;
            for _ in 0..30 {
                world.advance();
            }
            let steps = 240;
            let start = Instant::now();
            for _ in 0..steps {
                world.advance();
            }
            let time = start.elapsed().as_secs_f64() * 1000.0 / f64::from(steps);
            let mode = if never_sleep { "no sleeping chunks" } else { "sleeping chunks" };
            println!("{name:<32} {mode:<20} {time:6.3} ms per step");
        }
    }
}
