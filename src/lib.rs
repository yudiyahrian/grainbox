//! Grainbox: a box full of grains that fall, flow, burn and blow up.
//!
//! * [`material`] says what a grain can be made of.
//! * [`world`] moves the grains.
//! * [`scene`] fills the box with something to play with.
//! * [`render`] turns the world into a picture, with light from everything that glows.
//! * [`app`] is the window: the box, the shelf with the jars and the buttons.
//!
//! The first four know nothing about the screen, so they are tested on their own.

pub mod app;
pub mod material;
pub mod render;
pub mod scene;
mod theme;
pub mod world;
