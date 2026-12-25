//! Uses the app like a person does: with a mouse, a finger or the keyboard.

use egui::{Key, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use grainbox::app::Grainbox;
use grainbox::material::Material;
use grainbox::world::Gravity;

const DESKTOP: Vec2 = vec2(1280.0, 800.0);
const PHONE: Vec2 = vec2(390.0, 760.0);

fn open(size: Vec2) -> Harness<'static, Grainbox> {
    let mut harness = Harness::builder()
        .with_size(size)
        .with_step_dt(1.0 / 60.0)
        .build_eframe(|cc| Grainbox::with_context(&cc.egui_ctx));
    harness.run_steps(2);
    harness
}

fn count(harness: &Harness<'_, Grainbox>, kind: Material) -> usize {
    harness.state().world().expect("the box is there").count(kind)
}

#[test]
fn every_jar_pours_on_every_screen() {
    for size in [DESKTOP, PHONE, vec2(320.0, 540.0), vec2(844.0, 390.0), vec2(1920.0, 1080.0)] {
        let mut harness = open(size);
        for kind in Material::PICKABLE {
            harness.get_by_label("Empty").click();
            harness.run_steps(2);
            assert_eq!(harness.state().world().unwrap().population(), 0);
            harness.get_by_label(kind.name()).click();
            harness.run_steps(2);
            assert_eq!(harness.state().hand(), kind);
            let glass = harness.get_by_label("The box").rect();
            harness.drag_at(glass.center());
            harness.run_steps(3);
            assert!(count(&harness, kind) > 5, "{} does not pour at {size:?}", kind.name());
            harness.drop_at(glass.center());
            harness.run_steps(2);
        }
    }
}

#[test]
fn a_flick_leaves_no_gap() {
    let mut harness = open(DESKTOP);
    harness.get_by_label("Empty").click();
    harness.get_by_label("Stone").click();
    harness.run_steps(2);
    let glass = harness.get_by_label("The box").rect();
    harness.drag_at(glass.left_center() + vec2(2.0, 0.0));
    harness.run_steps(1);
    harness.drop_at(glass.right_center() - vec2(2.0, 0.0));
    harness.run_steps(2);
    let world = harness.state().world().unwrap();
    let row = world.row(world.height() / 2);
    assert!(row.iter().all(|grain| grain.kind == Material::Stone), "one line from side to side");
}

#[test]
fn the_eraser_takes_things_away() {
    let mut harness = open(DESKTOP);
    let before = count(&harness, Material::Stone);
    harness.get_by_label("Erase").click();
    harness.get_by_label("XL").click();
    harness.run_steps(2);
    let glass = harness.get_by_label("The box").rect();
    harness.drag_at(glass.center_bottom() - vec2(0.0, 60.0));
    harness.run_steps(2);
    assert!(count(&harness, Material::Stone) + 500 < before);
}

#[test]
fn the_keyboard_turns_and_pauses() {
    let mut harness = open(DESKTOP);
    for (key, gravity) in [
        (Key::ArrowLeft, Gravity::Left),
        (Key::ArrowUp, Gravity::Up),
        (Key::ArrowRight, Gravity::Right),
        (Key::ArrowDown, Gravity::Down),
        (Key::F, Gravity::Up),
    ] {
        harness.key_press(key);
        harness.run_steps(2);
        assert_eq!(harness.state().world().unwrap().gravity(), gravity);
    }
    harness.key_press(Key::Num2);
    harness.run_steps(2);
    assert_eq!(harness.state().hand(), Material::Water);

    harness.key_press(Key::Space);
    harness.run_steps(2);
    assert!(harness.state().is_paused());
    let steps = harness.state().world().unwrap().steps();
    harness.run_steps(10);
    assert_eq!(harness.state().world().unwrap().steps(), steps, "time stands still");
    harness.get_by_label("Go on").click();
    harness.run_steps(10);
    assert!(harness.state().world().unwrap().steps() > steps);
}
