# Grainbox

A box full of grains that fall, flow, burn and blow up. Pick a jar and pour.

**[Play it in your browser](https://www.yudiya.my.id/demos/grainbox)**

![A volcano in a wooden frame. Its lava has set the trees on fire. Below it, a shelf with jars of sand, water, fire and more](docs/screenshot.png)

- **12 materials** that react with each other. Lava turns to stone in water, acid eats almost anything, seeds grow when they get wet, and gunpowder should be kept away from fire.
- **A tap** that copies the first thing that touches it, forever.
- **Turn the box** with the arrow keys, or flip it to run the hourglass again.
- **Five scenes** to start from: a volcano, an hourglass, a garden, a powder keg and an empty box.
- **Show the work** marks the parts of the box that are being calculated right now.

More keys: `Space` pause, `F` flip, `C` clear, `[` and `]` brush size, `1` to `0` jars, `E` eraser.

## How it works

The box is a grid with one grain in every place. In each step, every grain looks at its neighbors and follows a few rules: sand falls down or slides to the side, water also runs sideways, fire lights what is next to it. Nobody programmed the dunes, the puddles or the burning trees. They come from the rules.

What makes it fast:

- **Sleeping chunks.** The grid is cut into squares of 16 × 16. A square in which nothing moves is skipped until something changes in it or next to it.
- **No checks at the edge.** The frame around the box is part of the grid, so a neighbor always exists.
- **Four bytes per grain.** Color, age, speed and direction are packed together.

Measured with `cargo run --release --example speed` on a grid of 600 × 340, the middle of nine runs on one core of a 2.1 GHz server:

| Scene | Everything awake | Sleeping chunks |
| ----- | ---------------: | --------------: |
| 60,000 grains of sand, falling and coming to rest | 1.05 ms per step | 0.06 ms per step |
| 60,000 drops of water, running | 2.92 ms per step | 2.12 ms per step |
| A burning forest | 0.73 ms per step | 0.11 ms per step |
| Everything asleep | 1.20 ms per step | 0.02 ms per step |

Skipping work is only allowed if nobody can tell the difference. That is why chance does not come from a generator with a state, where a skipped square would change every later number, but from a hash of the step and the place. A test runs six worlds twice, with and without sleeping, and compares every grain after every step.

| File | What it does |
| ---- | ------------ |
| `src/world.rs` | The grid, the rules, the chunks, explosions |
| `src/material.rs` | What each material is like |
| `src/scene.rs` | The scenes, drawn to fit every size |
| `src/render.rs` | Grains to pixels, and the light of everything that glows |
| `src/app.rs`, `src/theme.rs` | The box, the jars and the buttons |

## Run it

You need [Rust](https://rustup.rs).

```sh
cargo run --release              # as a desktop app
```

For the web version you also need [Trunk](https://trunkrs.dev):

```sh
rustup target add wasm32-unknown-unknown
trunk serve --release            # then open http://127.0.0.1:8080
```

## Built with

[egui](https://github.com/emilk/egui) for the interface, compiled to WebAssembly for the browser. The physics uses no library. The typeface is [Zilla Slab](https://github.com/typotheque/zilla-slab) by Typotheque, under the [Open Font License](assets/fonts/OFL.txt).
