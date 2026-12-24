use crate::glass::{Glass, Pane, Sky};
use crate::skin::{self, Feel, Ink, LINE, Lamp, Metrics, Part, Scene, Skin, Strip, Tag, Tagged, Way};
use eframe::egui::epaint::{CornerRadius, RectShape, StrokeKind};
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{Color32, Context, FontData, FontFamily, FontId, Galley, Id, Painter, Pos2, Rect, Shape, Stroke, Theme, Vec2, pos2, vec2};
use eframe::epaint::text::{FontInsert, FontPriority, InsertFontFamily, VariationCoords};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

pub const SIZE: Vec2 = vec2(748.0, 562.0);
pub const ZOOM: f32 = 1.2;

const MOON: Color32 = Color32::from_rgb(240, 244, 255);
const MIST: Color32 = Color32::from_rgb(180, 189, 216);
const DUSK: Color32 = Color32::from_rgb(98, 107, 136);
const BLACK: Color32 = Color32::BLACK;
const STARTS: [Color32; 5] = [
    Color32::from_rgb(104, 232, 156),
    Color32::from_rgb(196, 161, 255),
    Color32::from_rgb(112, 190, 255),
    Color32::from_rgb(240, 212, 150),
    Color32::from_rgb(255, 132, 124),
];
const BASTIONS: [Color32; 4] = [Color32::from_rgb(255, 158, 208), Color32::from_rgb(255, 164, 92), Color32::from_rgb(255, 226, 66), Color32::from_rgb(88, 230, 218)];

const PLAIN: &str = "midnight";
const HEAVY: &str = "midnight heavy";
const TYPEFACES: [[&str; 2]; 6] = [
    ["/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/SFNS.ttf"],
    ["C:\\Windows\\Fonts\\SegUIVar.ttf", "C:\\Windows\\Fonts\\SegUIVar.ttf"],
    ["C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\seguisb.ttf"],
    ["/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"],
    ["/usr/share/fonts/noto/NotoSans-Regular.ttf", "/usr/share/fonts/noto/NotoSans-Bold.ttf"],
    ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"],
];

const LEAST_SWEEP: f32 = 0.10;
const MOST_SWEEP: f32 = 1.15;
const EXPOSURE: f32 = 260.0;
const OPENING: f32 = 1.4;
const CLOSING: f32 = 0.6;
const SLIDE: f32 = 0.24;

#[derive(Clone, Copy)]
enum Voice {
    Body,
    Strong,
    Wide,
    Title,
}

#[derive(Clone, Copy)]
struct Glide {
    from: Rect,
    to: Rect,
    since: Instant,
}

pub struct Midnight {
    context: Context,
    metrics: Metrics,
    glass: Glass,
    moon: Cell<Pos2>,
    sweep: Cell<f32>,
    fading: Cell<Option<(f32, Instant)>>,
    glide: Cell<Option<Glide>>,
    still: Arc<AtomicBool>,
}

fn settle(part: f32) -> f32 {
    1.0 - (1.0 - part.clamp(0.0, 1.0)).powi(3)
}

fn prefers_stillness() -> Arc<AtomicBool> {
    let still = Arc::new(AtomicBool::new(false));
    if cfg!(target_os = "macos") {
        let answer = still.clone();
        std::thread::spawn(move || {
            let asked = std::process::Command::new("/usr/bin/defaults").args(["read", "com.apple.universalaccess", "reduceMotion"]).output();
            answer.store(asked.is_ok_and(|reply| reply.stdout.starts_with(b"1")), Ordering::Relaxed);
        });
    }
    still
}

fn learn_letters(context: &Context) {
    let found = TYPEFACES.iter().find_map(|[plain, heavy]| Some([std::fs::read(plain).ok()?, if plain == heavy { Vec::new() } else { std::fs::read(heavy).ok()? }]));
    let spare = || context.fonts(|f| f.definitions().font_data["Ubuntu-Light"].font.as_ref().as_ref().to_vec());
    let [plain, heavy] = found.unwrap_or_else(|| [spare(), Vec::new()]).map(|data| &*data.leak());
    for (name, data) in [(PLAIN, plain), (HEAVY, if heavy.is_empty() { plain } else { heavy })] {
        let family = InsertFontFamily { family: FontFamily::Name(name.into()), priority: FontPriority::Highest };
        context.add_font(FontInsert::new(name, FontData::from_static(data), vec![family]));
    }
}

fn line(painter: &Painter, points: &[[f32; 2]], at: Pos2, stroke: Stroke) {
    painter.add(Shape::line(points.iter().map(|[x, y]| at + vec2(*x, *y)).collect(), stroke));
}

fn slab(painter: &Painter, area: Rect, curve: f32, fill: Color32, edge: Stroke) {
    painter.add(RectShape::new(area, CornerRadius::from(curve), fill, edge, StrokeKind::Inside));
}

fn shade(tag: Tag) -> Color32 {
    match tag {
        Tag::Start(kind) => STARTS[kind],
        Tag::Bastion(kind) => BASTIONS[kind],
    }
}

fn moonlight(alpha: f32) -> Color32 {
    MOON.gamma_multiply(alpha)
}

fn halo(painter: &Painter, area: Rect, curve: f32) {
    painter.add(RectShape::stroke(area.expand(3.0), CornerRadius::from(curve + 3.0), Stroke::new(1.5, MOON), StrokeKind::Inside));
}

impl Midnight {
    pub fn new(context: &Context) -> Self {
        learn_letters(context);
        let metrics = Metrics {
            size: SIZE,
            theme: Theme::Dark,
            edge: 4.0,
            caption: 36.0,
            gap: 10.0,
            button: vec2(92.0, 23.0),
            lead: 26.0,
            strip: 26.0,
            page: 151.0,
            inset: vec2(6.0, 7.0),
            head: 24.0,
            row: 19.0,
            item: 17.0,
            sheet: 6.0,
            digits: vec2(8.0, 4.0),
            indent: 2.0,
            pad: 6.0,
            sill: 2.0,
            bar: 9.0,
            nub: 0.0,
            drop: [4.0, 5.0],
            tip: [24.0, 20.0, 15.0],
            status: 26.0,
            foot: 3.0,
            columns: [148.0, 90.0, 70.0, 86.0, 68.0],
            panes: [148.0, 104.0, 66.0],
        };
        Midnight {
            context: context.clone(),
            metrics,
            glass: Glass::default(),
            moon: Cell::new(Pos2::ZERO),
            sweep: Cell::new(0.0),
            fading: Cell::new(None),
            glide: Cell::new(None),
            still: prefers_stillness(),
        }
    }

    fn moves(&self) -> bool {
        !self.still.load(Ordering::Relaxed)
    }

    fn lay(&self, words: &str, voice: Voice, color: Color32, room: f32) -> Arc<Galley> {
        let (family, size, weight, width) = match voice {
            Voice::Body => (PLAIN, 10.8, 440.0, 100.0),
            Voice::Strong => (HEAVY, 10.8, 660.0, 100.0),
            Voice::Wide => (HEAVY, 10.4, 800.0, 118.0),
            Voice::Title => (HEAVY, 17.0, 900.0, 138.0),
        };
        let mut format = TextFormat::simple(FontId::new(size, FontFamily::Name(family.into())), color);
        format.coords = VariationCoords::new([(b"wght", weight), (b"wdth", width)]);
        let mut job = LayoutJob::single_section(words.to_string(), format);
        job.wrap = if room.is_finite() { TextWrapping::truncate_at_width(room.max(0.0)) } else { TextWrapping::no_max_width() };
        self.context.fonts_mut(|fonts| fonts.layout_job(job))
    }

    fn put(&self, painter: &Painter, left: Pos2, words: &str, voice: Voice, color: Color32, room: f32) -> f32 {
        let galley = self.lay(words, voice, color, room);
        let size = galley.size();
        painter.galley(pos2(left.x, left.y - size.y / 2.0), galley, color);
        size.x
    }

    fn put_centered(&self, painter: &Painter, at: Pos2, words: &str, voice: Voice, color: Color32) {
        let width = self.lay(words, voice, color, f32::INFINITY).size().x;
        self.put(painter, at - vec2(width / 2.0, 0.0), words, voice, color, f32::INFINITY);
    }

    fn pane_at(&self, area: Rect, curve: f32) -> Pane {
        Pane { area, tab: None, curve, tint: Color32::from_rgba_unmultiplied(4, 6, 14, 40), frost: 0.93, bend: 16.0, rim: 1.0, gleam: 0.036, lift: 0.0, moon: self.moon.get() }
    }

    fn exposed(&self, scene: Scene) -> f32 {
        let passed = scene.searched.as_secs_f32();
        if passed > 0.0 {
            let opening = if self.moves() { settle(passed / OPENING) } else { 1.0 };
            if opening < 1.0 && scene.live {
                self.context.request_repaint();
            }
            let sweep = LEAST_SWEEP * opening + (MOST_SWEEP - LEAST_SWEEP) * (1.0 - (-passed / EXPOSURE).exp());
            self.sweep.set(sweep);
            self.fading.set(None);
            return sweep;
        }
        let last = self.sweep.replace(0.0);
        if last > 0.0 && self.moves() {
            self.fading.set(Some((last, Instant::now())));
        }
        let Some((from, since)) = self.fading.get() else { return 0.0 };
        let left = 1.0 - settle(since.elapsed().as_secs_f32() / CLOSING);
        if left <= 0.0 {
            self.fading.set(None);
        } else {
            self.context.request_repaint();
        }
        from * left
    }

    fn slide(&self, to: Rect) -> Rect {
        let now = Instant::now();
        let place = |glide: Glide| {
            let part = settle((now - glide.since).as_secs_f32() / SLIDE);
            glide.from.lerp_towards(&glide.to, part)
        };
        let glide = match self.glide.get() {
            Some(glide) if glide.to == to => glide,
            Some(glide) if self.moves() => Glide { from: place(glide), to, since: now },
            _ => Glide { from: to, to, since: now },
        };
        self.glide.set(Some(glide));
        if glide.from != to && (now - glide.since).as_secs_f32() < SLIDE {
            self.context.request_repaint();
        }
        place(glide)
    }

    fn warmth(&self, name: &str, area: Rect, on: bool) -> f32 {
        let key = Id::unique(("midnight", name, area.min.x as i32, area.min.y as i32));
        self.context.animate_bool_with_time(key, on, if self.moves() { 0.10 } else { 0.0 })
    }

    fn lit_button(&self, painter: &Painter, area: Rect, words: &str, feel: Feel) {
        let warm = self.warmth(words, area, feel.over);
        let body = if feel.down { area.shrink(1.5) } else { area };
        painter.add(RectShape::filled(body.expand(5.0), CornerRadius::from(14.0), Color32::from_rgba_unmultiplied(150, 178, 255, (62.0 + 50.0 * warm) as u8)).with_blur_width(20.0));
        let fill = MOON.lerp_to_gamma(Color32::WHITE, warm);
        slab(painter, body, 9.0, fill, Stroke::NONE);
        self.put_centered(painter, body.center(), words, Voice::Wide, BLACK);
    }

    fn mark(&self, painter: &Painter, area: Rect, words: &str, on: bool, feel: Feel) {
        let color = if !feel.on { DUSK } else if on || feel.over { MOON } else { MIST };
        self.put(painter, pos2(area.left() + 21.0, area.center().y), words, Voice::Body, color, f32::INFINITY);
        if feel.focus {
            painter.add(RectShape::stroke(area.expand2(vec2(5.0, 1.0)), CornerRadius::from(6.0), Stroke::new(1.2, MOON), StrokeKind::Inside));
        }
    }

    fn mark_box(&self, painter: &Painter, area: Rect, curve: f32, tag: Option<Tag>, on: bool, feel: Feel) -> Rect {
        let color = tag.map_or(MOON, shade);
        let spot = Rect::from_center_size(pos2(area.left() + 7.5, area.center().y), Vec2::splat(if feel.down { 12.0 } else { 13.5 }));
        if on {
            slab(painter, spot, curve, if feel.on { color } else { DUSK.lerp_to_gamma(color, if tag.is_some() { 0.62 } else { 0.0 }) }, Stroke::NONE);
        } else {
            let edge = if !feel.on { 0.14 } else if feel.over { 0.75 } else { 0.42 };
            slab(painter, spot, curve, BLACK.gamma_multiply(0.45), Stroke::new(1.1, color.gamma_multiply(edge)));
        }
        spot
    }

    fn chevron(&self, painter: &Painter, at: Pos2, way: Way, reach: f32, color: Color32) {
        let tip = if way == Way::Up { -reach / 2.0 } else { reach / 2.0 };
        line(painter, &[[-reach, -tip], [0.0, tip], [reach, -tip]], at, Stroke::new(1.35, color));
    }
}

impl Skin for Midnight {
    fn metrics(&self) -> &Metrics {
        &self.metrics
    }

    fn zoom(&self, _: f32) -> f32 {
        ZOOM
    }

    fn clear(&self) -> [f32; 4] {
        [0.0; 4]
    }

    fn width(&self, words: &str) -> f32 {
        self.lay(words, Voice::Body, MOON, f32::INFINITY).size().x
    }

    fn write(&self, painter: &Painter, at: Pos2, words: &str, room: f32, ink: Ink) {
        let color = match ink {
            Ink::Plain => MOON,
            Ink::Hint => MIST,
            Ink::Picked => BLACK,
            Ink::Off | Ink::Faded => DUSK,
        };
        self.put(painter, at + vec2(0.0, LINE / 2.0), words, Voice::Body, color, room);
    }

    fn window(&self, painter: &Painter, all: Rect, scene: Scene) {
        let moon = pos2(all.right() - 128.0, all.top() + 234.0);
        self.moon.set(moon);
        let glow = self.context.animate_bool_with_time(Id::unique("moon glow"), scene.live, if self.moves() { 0.7 } else { 0.0 });
        self.glass.sky(painter, all, Sky { moon, half: 88.0, sweep: self.exposed(scene), glow, curve: if scene.large { 0.0 } else { 16.0 } });
    }

    fn caption(&self, painter: &Painter, bar: Rect, name: &str, about: &str, active: bool) {
        let left = pos2(bar.left() + 14.0, bar.center().y + 3.0);
        let width = self.put(painter, left, name, Voice::Title, if active { MOON } else { MIST }, f32::INFINITY);
        self.put(painter, left + vec2(width + 10.0, 1.5), about, Voice::Body, if active { MIST } else { DUSK }, f32::INFINITY);
    }

    fn lamp_area(&self, bar: Rect, index: usize) -> Rect {
        Rect::from_center_size(pos2(bar.right() - [76.0, 50.0, 24.0][index], bar.center().y + 3.0), Vec2::splat(24.0))
    }

    fn lamp(&self, painter: &Painter, area: Rect, lamp: Lamp, feel: Feel) {
        let warm = self.warmth("lamp", area, feel.over);
        let closing = lamp == Lamp::Close;
        let radius = if feel.down { 10.0 } else { 11.0 };
        painter.circle_filled(area.center(), radius, moonlight(warm * if closing { 1.0 } else { 0.16 }));
        if feel.focus {
            painter.circle_stroke(area.center(), 12.0, Stroke::new(1.2, MOON));
        }
        let color = if closing { MOON.lerp_to_gamma(BLACK, warm) } else { MOON };
        let stroke = Stroke::new(1.3, color);
        let at = area.center();
        match lamp {
            Lamp::Minimize => line(painter, &[[-4.0, 0.0], [4.0, 0.0]], at, stroke),
            Lamp::Maximize => slab(painter, Rect::from_center_size(at, Vec2::splat(8.5)), 1.5, Color32::TRANSPARENT, stroke),
            Lamp::Restore => {
                slab(painter, Rect::from_center_size(at + vec2(-1.2, 1.2), Vec2::splat(7.0)), 1.2, Color32::TRANSPARENT, stroke);
                line(painter, &[[-1.5, -4.2], [4.2, -4.2], [4.2, 1.5]], at, stroke);
            }
            Lamp::Close => {
                line(painter, &[[-3.6, -3.6], [3.6, 3.6]], at, stroke);
                line(painter, &[[3.6, -3.6], [-3.6, 3.6]], at, stroke);
            }
        }
    }

    fn grip(&self, painter: &Painter, area: Rect) {
        let corner = area.max - vec2(3.0, 3.0);
        for reach in [4.0, 8.0] {
            line(painter, &[[-reach, 0.0], [0.0, -reach]], corner, Stroke::new(1.1, DUSK));
        }
    }

    fn tab_areas(&self, area: Rect, titles: &[&str]) -> Vec<Rect> {
        let mut left = area.left();
        let place = |title: &&str| {
            let width = self.lay(title, Voice::Wide, MOON, f32::INFINITY).size().x;
            let tab = Rect::from_min_size(pos2(left, area.top()), vec2(width + 28.0, self.metrics.strip));
            left = tab.right();
            tab
        };
        titles.iter().map(place).collect()
    }

    fn tabs(&self, painter: &Painter, area: Rect, strip: Strip) {
        let Strip { places, titles, chosen, over, focus } = strip;
        let page = area.with_min_y(area.top() + self.metrics.strip);
        let tab = self.slide(places[chosen]);
        self.glass.pane(painter, Pane { tab: Some(tab.with_max_y(page.top() + 30.0)), ..self.pane_at(page, 14.0) });
        for (index, title) in titles.iter().enumerate() {
            let color = if index == chosen || over == Some(index) { MOON } else { MIST };
            self.put_centered(painter, places[index].center() + vec2(0.0, 1.0), title, Voice::Wide, color);
            if focus == Some(index) {
                painter.add(RectShape::stroke(places[index].shrink2(vec2(6.0, 4.0)), CornerRadius::from(6.0), Stroke::new(1.3, MOON), StrokeKind::Inside));
            }
        }
    }

    fn group(&self, painter: &Painter, area: Rect, title: &str, on: bool) {
        self.put(painter, area.min + vec2(2.0, LINE / 2.0 - 1.0), title, Voice::Strong, if on { MOON } else { DUSK }, f32::INFINITY);
    }

    fn button(&self, painter: &Painter, area: Rect, words: &str, part: Part, feel: Feel) {
        if feel.on && part != Part::Other {
            self.lit_button(painter, area, words, feel);
        } else {
            let warm = self.warmth(words, area, feel.over);
            let body = if feel.down { area.shrink(1.0) } else { area };
            let tint = Color32::from_rgba_unmultiplied(8, 10, 20, 50);
            self.glass.pane(painter, Pane { tint, bend: 9.0, gleam: 0.03 + 0.11 * warm, rim: if feel.on { 1.25 } else { 0.7 }, ..self.pane_at(body, 9.0) });
            self.put_centered(painter, body.center(), words, Voice::Strong, if feel.on { MOON } else { DUSK.lerp_to_gamma(MIST, 0.35) });
        }
        if feel.focus {
            halo(painter, area, 9.0);
        }
    }

    fn mark_size(&self, words: &str, _: Option<Tag>) -> Vec2 {
        vec2(self.width(words) + 22.0, 15.0)
    }

    fn swatch(&self, painter: &Painter, left: Pos2, tag: Tag, on: bool) -> f32 {
        let spot = Rect::from_min_size(left + vec2(0.0, 3.5), Vec2::splat(6.0));
        slab(painter, spot, 1.5, if on { shade(tag) } else { DUSK }, Stroke::NONE);
        11.0
    }

    fn check(&self, painter: &Painter, area: Rect, words: &str, tag: Option<Tag>, on: bool, feel: Feel) {
        let spot = self.mark_box(painter, area, 3.5, tag, on, feel);
        if on {
            line(painter, &[[-3.2, 0.2], [-0.9, 2.6], [3.4, -2.6]], spot.center(), Stroke::new(1.8, BLACK));
        }
        self.mark(painter, area, words, on, feel);
    }

    fn radio(&self, painter: &Painter, area: Rect, words: &str, on: bool, feel: Feel) {
        let spot = self.mark_box(painter, area, 7.0, None, on, feel);
        if on {
            painter.circle_filled(spot.center(), 2.6, BLACK);
        }
        self.mark(painter, area, words, on, feel);
    }

    fn well(&self, painter: &Painter, area: Rect, feel: Feel) {
        let edge = if !feel.on { 0.08 } else if feel.focus { 0.95 } else if feel.over { 0.40 } else { 0.20 };
        slab(painter, area, 6.0, BLACK.gamma_multiply(if feel.on { 0.52 } else { 0.25 }), Stroke::new(if feel.focus { 1.3 } else { 1.0 }, moonlight(edge)));
    }

    fn picked(&self, painter: &Painter, area: Rect) {
        slab(painter, area.expand2(vec2(1.5, 0.5)), 2.5, MOON, Stroke::NONE);
    }

    fn caret(&self, painter: &Painter, at: Pos2) {
        painter.rect_filled(Rect::from_min_size(at + vec2(0.5, 0.0), vec2(1.2, LINE)), 0.0, MOON);
    }

    fn arrow(&self, painter: &Painter, area: Rect, way: Way, _: bool, feel: Feel) {
        let color = if !feel.on { DUSK.gamma_multiply(0.6) } else if feel.over { MOON } else { MIST };
        let lean = vec2(-1.0, if way == Way::Up { 1.0 } else { -1.0 } + if !feel.down { 0.0 } else if way == Way::Up { -1.0 } else { 1.0 });
        self.chevron(painter, area.center() + lean, way, 2.9, color);
    }

    fn chooser(&self, painter: &Painter, area: Rect, knob: Rect, words: &str, open: bool, feel: Feel) {
        self.well(painter, area, Feel { focus: feel.focus || open, ..feel });
        let color = if !feel.on { DUSK.gamma_multiply(0.6) } else if feel.over || open { MOON } else { MIST };
        self.chevron(painter, knob.center() - vec2(1.0, 0.0), if open { Way::Up } else { Way::Down }, 3.4, color);
        let left = pos2(area.left() + 8.0, area.center().y);
        self.put(painter, left, words, Voice::Body, if feel.on { MOON } else { DUSK }, knob.left() - left.x - 2.0);
    }

    fn drop(&self, painter: &Painter, area: Rect) {
        self.glass.refresh(painter, area);
        let tint = Color32::from_rgba_unmultiplied(12, 15, 28, 188);
        self.glass.pane(painter, Pane { tint, lift: 1.0, rim: 1.5, bend: 10.0, frost: 2.3, ..self.pane_at(area, 9.0) });
    }

    fn sheet(&self, painter: &Painter, area: Rect, large: bool, on: bool) {
        if large {
            self.glass.pane(painter, self.pane_at(area, 14.0));
        } else {
            self.well(painter, area, Feel { on, ..Default::default() });
        }
    }

    fn line(&self, painter: &Painter, area: Rect, picked: bool, over: bool) {
        if picked {
            slab(painter, area, 5.0, MOON, Stroke::NONE);
        } else if over {
            slab(painter, area, 5.0, moonlight(0.09), Stroke::NONE);
        }
    }

    fn head(&self, painter: &Painter, area: Rect, name: &str, backwards: Option<bool>, feel: Feel) {
        let color = if feel.over || backwards.is_some() { MOON } else { MIST };
        let left = pos2(area.left() + 6.0, area.center().y - 1.0);
        let width = self.put(painter, left, name, Voice::Strong, color, f32::INFINITY);
        if let Some(backwards) = backwards {
            self.chevron(painter, left + vec2(width + 9.0, 0.5), if backwards { Way::Down } else { Way::Up }, 3.0, MOON);
        }
        painter.hline(area.x_range(), area.bottom() - 0.5, Stroke::new(0.8, moonlight(0.16)));
    }

    fn corner(&self, painter: &Painter, area: Rect) {
        painter.hline(area.x_range(), area.top() + self.metrics.head - 0.5, Stroke::new(0.8, moonlight(0.16)));
    }

    fn cell(&self, painter: &Painter, at: Pos2, cell: skin::Cell) {
        let skin::Cell { column, words, tag, room, picked } = cell;
        let voice = if column == 0 { Voice::Strong } else { Voice::Body };
        let color = match (tag, column) {
            (Some(tag), _) if picked => BLACK.lerp_to_gamma(shade(tag), 0.42),
            _ if picked => BLACK,
            (Some(tag), _) => shade(tag),
            (None, 0 | 5) => MOON,
            _ => MIST,
        };
        self.put(painter, at + vec2(0.0, LINE / 2.0), words, voice, color, room);
    }

    fn track(&self, _: &Painter, _: Rect) {}

    fn thumb(&self, painter: &Painter, area: Rect, feel: Feel) {
        let wide = if feel.over || feel.down { 5.0 } else { 3.5 };
        let bar = Rect::from_min_max(pos2(area.right() - wide, area.top() + 1.0), pos2(area.right(), area.bottom() - 1.0));
        slab(painter, bar, wide / 2.0, moonlight(if feel.down { 0.9 } else if feel.over { 0.6 } else { 0.35 }), Stroke::NONE);
    }

    fn pane(&self, painter: &Painter, area: Rect, index: usize, words: &str) {
        let (voice, color) = match index {
            0 => (Voice::Body, MOON),
            1 => (Voice::Wide, MOON),
            _ => (Voice::Body, MIST),
        };
        let left = pos2(area.left() + if index == 0 { 16.0 } else { 4.0 }, area.center().y);
        self.put(painter, left, words, voice, color, area.right() - left.x - 4.0);
    }

    fn tip(&self, painter: &Painter, area: Rect, lines: &[Tagged]) {
        self.glass.refresh(painter, area);
        let tint = Color32::from_rgba_unmultiplied(14, 17, 31, 196);
        self.glass.pane(painter, Pane { tint, lift: 1.0, rim: 1.5, bend: 10.0, frost: 2.3, ..self.pane_at(area, 10.0) });
        for (row, (words, tag)) in lines.iter().enumerate() {
            let left = pos2(area.left() + 12.0, area.top() + 10.0 + (row as f32 + 0.5) * self.metrics.tip[2]);
            self.put(painter, left, words, Voice::Body, tag.map_or(MOON, shade), f32::INFINITY);
        }
    }
}
