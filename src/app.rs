//! The window: the box, the shelf and the buttons.

use crate::material::Material;
use crate::render::Renderer;
use crate::scene::Scene;
use crate::theme;
use crate::world::{Gravity, World};
use egui::{
    Color32, ColorImage, Context, Key, Pos2, Rect, Role, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui,
    WidgetInfo, pos2, vec2,
};

const STEPS_PER_SECOND: f32 = 60.0;
/// More places than this would be too slow on an ordinary phone or laptop.
const MOST_PLACES: f32 = 175_000.0;
/// Name and radius of the brushes, in grains.
const BRUSHES: [(&str, f32); 4] = [("S", 1.5), ("M", 4.0), ("L", 9.0), ("XL", 18.0)];

/// One jar on the shelf. What is inside is a world of its own.
struct Jar {
    kind: Material,
    world: World,
    picture: TextureHandle,
    /// Steps for which it is still being shaken.
    shaking: u32,
}

impl Jar {
    const SIZE: usize = 24;

    fn new(ctx: &Context, kind: Material) -> Self {
        let blank = ColorImage::filled([Self::SIZE; 2], Color32::BLACK);
        let mut jar = Self {
            kind,
            world: World::new(Self::SIZE, Self::SIZE, 1 + kind as u64),
            picture: ctx.load_texture(kind.name(), blank, TextureOptions::NEAREST),
            shaking: 0,
        };
        jar.fill();
        jar
    }

    fn name(&self) -> &'static str {
        if self.kind == Material::Air { "Erase" } else { self.kind.name() }
    }

    fn fill(&mut self) {
        let size = Self::SIZE;
        self.world.clear();
        for y in 0..size {
            for x in 0..size {
                match self.kind {
                    Material::Air => {}
                    Material::Fire if y == size - 1 => self.world.set_tap(x, y, Material::Fire),
                    Material::Tap if y == 3 && (9..15).contains(&x) => self.world.set_tap(x, y, Material::Water),
                    Material::Fire | Material::Tap => {}
                    kind if y > size / 4 => self.world.set(x, y, kind),
                    _ => {}
                }
            }
        }
    }

    fn advance(&mut self) {
        self.world.set_gravity(match self.shaking / 9 {
            0 => Gravity::Down,
            n if n % 2 == 0 => Gravity::Left,
            _ => Gravity::Right,
        });
        self.shaking = self.shaking.saturating_sub(1);
        self.world.advance();
        if self.kind == Material::Tap && self.world.count(Material::Water) > Self::SIZE * Self::SIZE / 2 {
            self.fill();
        }
    }
}

pub struct Grainbox {
    /// Missing until the size of the window is known.
    world: Option<World>,
    renderer: Renderer,
    picture: TextureHandle,
    scene: Scene,
    /// What the pointer pours. Air takes things away.
    hand: Material,
    brush: usize,
    paused: bool,
    show_chunks: bool,
    /// Time that was not enough for a whole step yet, in steps.
    due: f32,
    /// Where the pointer poured last, in grains.
    last: Option<(f32, f32)>,
    jars: Vec<Jar>,
    caption: (String, f64),
    /// How long a step takes, in milliseconds. Changes slowly, so that it can be read.
    cost: f32,
}

impl Grainbox {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_context(&cc.egui_ctx)
    }

    pub fn with_context(ctx: &Context) -> Self {
        theme::install(ctx);
        let scene = Scene::Volcano;
        Self {
            world: None,
            renderer: Renderer::default(),
            picture: ctx.load_texture("box", ColorImage::filled([1, 1], Color32::BLACK), TextureOptions::NEAREST),
            scene,
            hand: Material::Sand,
            brush: 1,
            paused: false,
            show_chunks: false,
            due: 0.0,
            last: None,
            jars: Material::PICKABLE.into_iter().chain([Material::Air]).map(|kind| Jar::new(ctx, kind)).collect(),
            caption: (scene.hint().to_owned(), 0.0),
            cost: 0.0,
        }
    }

    pub fn world(&self) -> Option<&World> {
        self.world.as_ref()
    }

    pub fn hand(&self) -> Material {
        self.hand
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    fn say(&mut self, ctx: &Context, text: &str) {
        self.caption = (text.to_owned(), ctx.input(|input| input.time));
    }

    fn load(&mut self, ctx: &Context, scene: Scene) {
        self.scene = scene;
        if let Some(world) = &mut self.world {
            scene.build(world);
        }
        self.paused = false;
        self.say(ctx, scene.hint());
    }

    fn pick(&mut self, ctx: &Context, jar: usize) {
        let jar = &mut self.jars[jar];
        jar.shaking = 45;
        self.hand = jar.kind;
        let about = if self.hand == Material::Air { "Takes everything away." } else { self.hand.about() };
        self.say(ctx, about);
    }

    fn turn(&mut self, to: Gravity) {
        if let Some(world) = &mut self.world {
            world.set_gravity(to);
        }
    }

    fn gravity(&self) -> Gravity {
        self.world.as_ref().map_or(Gravity::Down, World::gravity)
    }

    fn shortcuts(&mut self, ui: &Ui) {
        let pressed = |key| ui.input(|input| input.key_pressed(key));
        // A focused button already answers to the space bar.
        if pressed(Key::Space) && ui.memory(|memory| memory.focused().is_none()) {
            self.paused = !self.paused;
        }
        let arrows = [Key::ArrowDown, Key::ArrowLeft, Key::ArrowUp, Key::ArrowRight];
        for (key, gravity) in arrows.into_iter().zip(Gravity::ALL) {
            if pressed(key) {
                self.turn(gravity);
            }
        }
        if pressed(Key::F) {
            self.turn(self.gravity().opposite());
        }
        if pressed(Key::C) {
            self.load(ui.ctx(), Scene::Empty);
        }
        if pressed(Key::OpenBracket) {
            self.brush = self.brush.saturating_sub(1);
        }
        if pressed(Key::CloseBracket) {
            self.brush = (self.brush + 1).min(BRUSHES.len() - 1);
        }
        let numbers = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
            Key::Num0,
            Key::Minus,
            Key::Equals,
            Key::E,
        ];
        for (jar, key) in numbers.into_iter().enumerate() {
            if pressed(key) {
                self.pick(ui.ctx(), jar);
            }
        }
    }

    /// Moves the box and the jars on by the time since the last picture.
    fn advance(&mut self, seconds: f32) {
        self.due = (self.due + seconds * STEPS_PER_SECOND).min(3.0);
        while self.due >= 1.0 {
            self.due -= 1.0;
            for jar in &mut self.jars {
                jar.advance();
            }
            if let Some(world) = &mut self.world
                && !self.paused
            {
                let start = now();
                world.advance();
                self.cost += ((now() - start) as f32 - self.cost) * 0.04;
            }
        }
    }

    fn header(&mut self, ui: &Ui, mut rect: Rect, wide: bool) {
        let size = if wide { 34.0 } else { 25.0 };
        ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, "Grainbox", theme::bold(size), theme::PAPER);
        let (width, gap) = if wide { (84.0, 10.0) } else { (62.0, 6.0) };
        let pause = if self.paused { "Go on" } else { "Pause" };
        if theme::button(ui, theme::cut_right(&mut rect, width), pause, self.paused).clicked() {
            self.paused = !self.paused;
        }
        theme::cut_right(&mut rect, gap);
        if theme::button(ui, theme::cut_right(&mut rect, width), "Turn", false).clicked() {
            let next = (Gravity::ALL.iter().position(|&g| g == self.gravity()).unwrap_or(0) + 1) % 4;
            self.turn(Gravity::ALL[next]);
        }
        theme::cut_right(&mut rect, gap);
        if theme::button(ui, theme::cut_right(&mut rect, width), "Flip", false).clicked() {
            self.turn(self.gravity().opposite());
        }
    }

    fn scenes(&mut self, ui: &Ui, rect: Rect, gap: f32) {
        for (n, scene) in Scene::ALL.into_iter().enumerate() {
            let place = theme::column(rect, n, Scene::ALL.len(), gap);
            if theme::button(ui, place, scene.name(), self.scene == scene).clicked() {
                self.load(ui.ctx(), scene);
            }
        }
    }

    fn brushes(&mut self, ui: &Ui, rect: Rect, gap: f32) {
        for (n, (name, _)) in BRUSHES.into_iter().enumerate() {
            if theme::button(ui, theme::column(rect, n, BRUSHES.len(), gap), name, self.brush == n).clicked() {
                self.brush = n;
            }
        }
    }

    fn chunk_switch(&mut self, ui: &Ui, rect: Rect) {
        if theme::button(ui, rect, "Show the work", self.show_chunks).clicked() {
            self.show_chunks = !self.show_chunks;
            if self.show_chunks {
                self.say(ui.ctx(), "Only the marked squares are calculated. The rest is asleep.");
            }
        }
    }

    fn shelf(&mut self, ui: &Ui, rect: Rect, jars: std::ops::Range<usize>, places: usize) {
        let board = 9.0;
        let (stand, plank) = rect.split_top_bottom_at_y(rect.bottom() - board);
        theme::plank(ui.painter(), plank);
        let gap = if stand.width() < 600.0 { 5.0 } else { 14.0 };
        let first = jars.start;
        for n in jars {
            let place = theme::column(stand, n - first, places, gap);
            let jar = &self.jars[n];
            if theme::jar(ui, place, jar.picture.id(), jar.name(), self.hand == jar.kind).clicked() {
                self.pick(ui.ctx(), n);
            }
        }
    }

    fn wide(&mut self, ui: &Ui, mut screen: Rect) {
        screen = screen.shrink2(vec2(24.0, 0.0));
        let header = theme::cut_top(&mut screen, 58.0);
        self.header(ui, header.shrink2(vec2(0.0, 11.0)), true);
        let mut bottom = theme::cut_bottom(&mut screen, 58.0).shrink2(vec2(0.0, 11.0));
        let scenes = theme::cut_left(&mut bottom, (screen.width() * 0.5).min(560.0));
        self.scenes(ui, scenes, 8.0);
        self.chunk_switch(ui, theme::cut_right(&mut bottom, 140.0));
        theme::cut_right(&mut bottom, 24.0);
        let brushes = theme::cut_right(&mut bottom, 190.0);
        self.brushes(ui, brushes, 8.0);
        let label = pos2(brushes.left() - 10.0, brushes.center().y);
        ui.painter().text(label, egui::Align2::RIGHT_CENTER, "Brush", theme::body(15.5), theme::PAPER);

        let height = (screen.height() * 0.17).clamp(78.0, 122.0);
        let shelf = theme::cut_bottom(&mut screen, height);
        self.shelf(ui, shelf, 0..self.jars.len(), self.jars.len());
        theme::cut_bottom(&mut screen, 26.0);
        self.tank(ui, screen, 14.0);
    }

    fn tall(&mut self, ui: &Ui, mut screen: Rect) {
        screen = screen.shrink2(vec2(10.0, 0.0));
        let header = theme::cut_top(&mut screen, 50.0);
        self.header(ui, header.shrink2(vec2(0.0, 8.0)), false);
        let row = |screen: &mut Rect| theme::cut_bottom(screen, 44.0).shrink2(vec2(0.0, 4.0));
        let mut tools = row(&mut screen);
        self.chunk_switch(ui, theme::cut_right(&mut tools, 116.0));
        theme::cut_right(&mut tools, 14.0);
        self.brushes(ui, tools, 6.0);
        let scenes = row(&mut screen);
        self.scenes(ui, scenes, 5.0);
        let half = self.jars.len().div_ceil(2);
        let lower = theme::cut_bottom(&mut screen, 66.0);
        self.shelf(ui, lower, half..self.jars.len(), half);
        theme::cut_bottom(&mut screen, 7.0);
        let upper = theme::cut_bottom(&mut screen, 66.0);
        self.shelf(ui, upper, 0..half, half);
        theme::cut_bottom(&mut screen, 20.0);
        self.tank(ui, screen, 8.0);
    }

    fn tank(&mut self, ui: &Ui, area: Rect, thick: f32) {
        let area = area.shrink(thick);
        let density = ui.pixels_per_point();
        let snap = |size: f32| (size * density).round() / density;
        let world = self.world.get_or_insert_with(|| {
            // The size of a grain, in whole pixels.
            let grain = ((area.area() / MOST_PLACES).sqrt().max(2.0) * density).ceil() / density;
            let (width, height) = ((area.width() / grain) as usize, (area.height() / grain) as usize);
            let mut world = World::new(width.max(40), height.max(40), 7);
            self.scene.build(&mut world);
            world
        });
        // The window can change, the world stays. It is drawn as big as possible.
        let (width, height) = (world.width() as f32, world.height() as f32);
        let grain =
            (((area.width() / width).min(area.height() / height) * density).floor() / density).max(1.0 / density);
        let size = vec2(width * grain, height * grain);
        let min = area.center() - size / 2.0;
        let rect = Rect::from_min_size(pos2(snap(min.x), snap(min.y)), size);

        let response = ui.interact(rect, ui.scope_id().with("box"), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "The box"));
        let radius = BRUSHES[self.brush].1;
        let to_grains = |pos: Pos2| ((pos.x - rect.left()) / grain, (pos.y - rect.top()) / grain);
        // A quick flick can move and let go within one frame, so the release counts as well.
        let held = response.is_pointer_button_down_on();
        if (held || ui.input(|input| input.pointer.any_released()))
            && let Some(pos) = response.interact_pointer_pos()
        {
            let (x, y) = to_grains(pos);
            let (from_x, from_y) = self.last.unwrap_or((x, y));
            let dabs = ((x - from_x).hypot(y - from_y) / (radius * 0.7)).ceil().max(1.0);
            for n in 1..=dabs as usize {
                let t = n as f32 / dabs;
                world.dab(from_x + (x - from_x) * t, from_y + (y - from_y) * t, radius, self.hand);
            }
            self.last = held.then_some((x, y));
        }

        self.picture.set(self.renderer.paint(world), TextureOptions::NEAREST);
        let painter = ui.painter();
        theme::frame(painter, rect, thick);
        painter.image(self.picture.id(), rect, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);

        let clipped = painter.with_clip_rect(rect);
        if self.show_chunks {
            for [left, top, right, bottom] in world.awake_chunks() {
                let corner = |x: usize, y: usize| rect.min + vec2(x as f32, y as f32) * grain;
                let chunk = Rect::from_min_max(corner(left, top), corner(right, bottom));
                clipped.rect_stroke(
                    chunk,
                    0.0,
                    Stroke::new(1.0, theme::BRASS_LIT.gamma_multiply(0.7)),
                    StrokeKind::Inside,
                );
            }
        }
        if let Some(pos) = response.hover_pos() {
            clipped.circle_stroke(pos, radius * grain, Stroke::new(1.5, theme::PAPER.gamma_multiply(0.8)));
        }
        let (text, since) = &self.caption;
        let age = ui.input(|input| input.time) - since;
        let opacity = (5.5 - age).clamp(0.0, 1.0) as f32;
        if opacity > 0.0 {
            let size = if rect.width() > 600.0 { 18.0 } else { 15.0 };
            theme::caption(&clipped, rect.center_top() + vec2(0.0, 12.0), rect.width() - 20.0, text, size, opacity);
        }

        let work = world.work();
        let mut stats = format!("{} grains", thousands(world.population()));
        if self.show_chunks {
            stats = format!("{stats}   {} of {} squares awake", work.awake, work.chunks);
        } else if rect.width() > 600.0 {
            stats = format!("{stats}   {:.1} ms per step", self.cost);
        }
        theme::plaque(
            painter,
            rect.center_bottom() + vec2(0.0, thick * 0.6),
            &stats,
            if thick > 10.0 { 15.0 } else { 13.0 },
        );
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.shortcuts(ui);
        self.advance(ui.input(|input| input.stable_dt));
        for jar in &mut self.jars {
            jar.picture.set(self.renderer.paint(&jar.world), TextureOptions::NEAREST);
        }
        let screen = ui.max_rect();
        ui.painter().rect_filled(screen, 0.0, theme::WALL);
        if screen.width() >= 760.0 {
            self.wide(ui, screen);
        } else {
            self.tall(ui, screen);
        }
        ui.request_repaint();
    }
}

impl eframe::App for Grainbox {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

/// 12345 becomes 12,345.
fn thousands(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (n, digit) in digits.chars().enumerate() {
        if n > 0 && (digits.len() - n).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// Milliseconds since some moment in the past.
fn now() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return eframe::web_sys::window().and_then(|window| window.performance()).map_or(0.0, |clock| clock.now());
    #[cfg(not(target_arch = "wasm32"))]
    {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * 1000.0
    }
}

#[cfg(test)]
mod tests {
    use super::thousands;

    #[test]
    fn numbers_are_easy_to_read() {
        let numbers = [0, 7, 999, 1000, 12_345, 1_234_567].map(thousands);
        assert_eq!(numbers, ["0", "7", "999", "1,000", "12,345", "1,234,567"]);
    }
}
