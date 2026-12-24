use crate::lettering::Lettering;
use crate::skin::{Cell, Feel, Ink, KNOB, LINE, Lamp, Metrics, Part, Scene, Skin, Strip, Tag, Tagged, Way};
use eframe::egui::{Color32, Context, IconData, Mesh, Painter, Pos2, Rect, Shape, Theme, Vec2, pos2, vec2};

const FACE: Color32 = Color32::from_rgb(212, 208, 200);
const WHITE: Color32 = Color32::WHITE;
const SHADOW: Color32 = Color32::from_rgb(128, 128, 128);
const DARK: Color32 = Color32::from_rgb(64, 64, 64);
const BLACK: Color32 = Color32::BLACK;
const NAVY: Color32 = Color32::from_rgb(10, 36, 106);
const SKY: Color32 = Color32::from_rgb(166, 202, 240);
const TIP: Color32 = Color32::from_rgb(255, 255, 225);

const STARTS: [Color32; 5] = [
    Color32::from_rgb(0, 152, 56),
    Color32::from_rgb(136, 56, 200),
    Color32::from_rgb(24, 112, 216),
    Color32::from_rgb(216, 184, 112),
    Color32::from_rgb(208, 32, 32),
];
const BASTIONS: [Color32; 4] = [Color32::from_rgb(240, 128, 184), Color32::from_rgb(240, 120, 16), Color32::from_rgb(255, 216, 0), Color32::from_rgb(0, 176, 168)];
const SWATCH: f32 = 12.0;

pub const SIZE: Vec2 = vec2(728.0, 540.0);
const TICK: [&str; 7] = ["......#", ".....##", "#...###", "##.###.", "#####..", ".###...", "..#...."];
const RING: [&str; 12] = [
    "....ssss....", "..ssddddss..", ".sddoooooow.", ".sdooooooow.", "sdoooooooolw", "sdoooooooolw", "sdoooooooolw", "sdoooooooolw", ".sdoooooolw.", ".sloooooolw.", "..wwllllww..", "....wwww....",
];
const DOWN: [&str; 4] = ["#######", ".#####.", "..###..", "...#..."];
const UP: [&str; 4] = ["...#...", "..###..", ".#####.", "#######"];
const SMALL_DOWN: [&str; 3] = ["#####", ".###.", "..#.."];
const SMALL_UP: [&str; 3] = ["..#..", ".###.", "#####"];
const CLOSE: [&str; 7] = ["##....##", ".##..##.", "..####..", "...##...", "..####..", ".##..##.", "##....##"];
const GROW: [&str; 9] = ["#########", "#########", "#.......#", "#.......#", "#.......#", "#.......#", "#.......#", "#.......#", "#########"];
const RESTORE: [&str; 9] = ["..######", "..######", "..#....#", "######.#", "######.#", "#....###", "#....#..", "#....#..", "######.."];
const SHRINK: [&str; 2] = ["######", "######"];
const PICTURE: [&str; 16] = [
    "gGggGgGggG......",
    "GggGggGgGg......",
    "dGgdGddgdG......",
    "ddddeddddd......",
    "deddddeddd......",
    "dddde.kkkk......",
    "dedd.kccwck.....",
    "ddddkccwwcck....",
    "dddekcwwcccck...",
    "eddkcccccccck...",
    "....kccccccck...",
    "....kcccccck....",
    ".....kccccko....",
    "......kkkkooo...",
    "..........ooooo.",
    "............oo..",
];

fn paint(letter: char) -> Option<Color32> {
    Some(match letter {
        'g' => Color32::from_rgb(94, 157, 52),
        'G' => Color32::from_rgb(122, 189, 74),
        'd' => Color32::from_rgb(134, 96, 67),
        'e' => Color32::from_rgb(108, 74, 50),
        'k' => BLACK,
        'c' => SKY,
        'w' => WHITE,
        'o' => Color32::from_rgb(192, 144, 48),
        _ => return None,
    })
}

pub fn icon() -> IconData {
    let scale = 16;
    let side = 16 * scale;
    let mut rgba = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let color = PICTURE[y / scale].chars().nth(x / scale).and_then(paint).unwrap_or(Color32::TRANSPARENT);
            rgba.extend_from_slice(&color.to_array());
        }
    }
    IconData { rgba, width: side as u32, height: side as u32 }
}

fn block(painter: &Painter, area: Rect, color: Color32) {
    let mut mesh = Mesh::default();
    mesh.add_colored_rect(area, color);
    painter.add(Shape::mesh(mesh));
}

fn frame(painter: &Painter, area: Rect, upper: Color32, lower: Color32) {
    let mut mesh = Mesh::default();
    let (min, max) = (area.min, area.max);
    mesh.add_colored_rect(Rect::from_min_max(min, pos2(max.x - 1.0, min.y + 1.0)), upper);
    mesh.add_colored_rect(Rect::from_min_max(min, pos2(min.x + 1.0, max.y - 1.0)), upper);
    mesh.add_colored_rect(Rect::from_min_max(pos2(min.x, max.y - 1.0), max), lower);
    mesh.add_colored_rect(Rect::from_min_max(pos2(max.x - 1.0, min.y), max), lower);
    painter.add(Shape::mesh(mesh));
}

fn raised(painter: &Painter, area: Rect) {
    block(painter, area, FACE);
    frame(painter, area, WHITE, DARK);
    frame(painter, area.shrink(1.0), FACE, SHADOW);
}

fn sunken(painter: &Painter, area: Rect, fill: Color32) {
    block(painter, area, fill);
    frame(painter, area, SHADOW, WHITE);
    frame(painter, area.shrink(1.0), DARK, FACE);
}

fn flat(painter: &Painter, area: Rect) {
    frame(painter, area, SHADOW, SHADOW);
    frame(painter, area.shrink(1.0), FACE, FACE);
}

fn stamp(painter: &Painter, at: Pos2, rows: &[&str], color: impl Fn(char) -> Option<Color32>) {
    let mut mesh = Mesh::default();
    for (y, row) in rows.iter().enumerate() {
        for (x, letter) in row.chars().enumerate() {
            if let Some(color) = color(letter) {
                mesh.add_colored_rect(Rect::from_min_size(at + vec2(x as f32, y as f32), Vec2::splat(1.0)), color);
            }
        }
    }
    painter.add(Shape::mesh(mesh));
}

fn solid(color: Color32) -> impl Fn(char) -> Option<Color32> {
    move |letter| (letter == '#').then_some(color)
}

fn dotted(painter: &Painter, area: Rect) {
    let mut mesh = Mesh::default();
    let (width, height) = (area.width() as i32, area.height() as i32);
    let edge = (0..width).flat_map(|x| [(x, 0), (x, height - 1)]).chain((1..height - 1).flat_map(|y| [(0, y), (width - 1, y)]));
    for (x, y) in edge.filter(|(x, y)| (x + y) % 2 == 0) {
        mesh.add_colored_rect(Rect::from_min_size(area.min + vec2(x as f32, y as f32), Vec2::splat(1.0)), BLACK);
    }
    painter.add(Shape::mesh(mesh));
}

fn shade(tag: Tag) -> Color32 {
    match tag {
        Tag::Start(kind) => STARTS[kind],
        Tag::Bastion(kind) => BASTIONS[kind],
    }
}

fn ink(on: bool) -> Ink {
    if on { Ink::Plain } else { Ink::Off }
}

fn nudge(down: bool) -> Vec2 {
    if down { vec2(1.0, 1.0) } else { Vec2::ZERO }
}

pub struct Classic {
    face: Lettering,
    metrics: Metrics,
}

impl Classic {
    pub fn new(context: &Context) -> Self {
        let metrics = Metrics {
            size: SIZE,
            theme: Theme::Light,
            edge: 4.0,
            caption: 18.0,
            gap: 8.0,
            button: vec2(85.0, 23.0),
            lead: 0.0,
            strip: 20.0,
            page: 143.0,
            inset: Vec2::ZERO,
            head: 18.0,
            row: 14.0,
            item: LINE,
            sheet: 2.0,
            digits: vec2(5.0, 3.0),
            indent: 10.0,
            pad: 2.0,
            sill: 0.0,
            bar: KNOB,
            nub: KNOB,
            drop: [0.0, 1.0],
            tip: [7.0, 4.0, LINE],
            status: 19.0,
            foot: 5.0,
            columns: [132.0, 98.0, 60.0, 92.0, 62.0],
            panes: [128.0, 88.0, 70.0],
        };
        Classic { face: Lettering::new(context), metrics }
    }

    fn mark(&self, painter: &Painter, area: Rect, words: &str, tag: Option<Tag>, feel: Feel) {
        let mut at = area.min + vec2(18.0, 1.0);
        if let Some(tag) = tag {
            at.x += self.swatch(painter, at, tag, true);
        }
        self.write(painter, at, words, f32::INFINITY, ink(feel.on));
        if feel.focus {
            dotted(painter, Rect::from_min_size(at - vec2(2.0, 0.0), vec2(self.width(words) + 4.0, LINE + 1.0)));
        }
    }
}

impl Skin for Classic {
    fn metrics(&self) -> &Metrics {
        &self.metrics
    }

    fn zoom(&self, native: f32) -> f32 {
        native.round().max(1.0) / native
    }

    fn clear(&self) -> [f32; 4] {
        FACE.to_normalized_gamma_f32()
    }

    fn width(&self, words: &str) -> f32 {
        self.face.width(words, false)
    }

    fn write(&self, painter: &Painter, at: Pos2, words: &str, room: f32, ink: Ink) {
        let words = &self.face.fit(words, room);
        if ink == Ink::Off {
            self.face.write(painter, at + vec2(1.0, 1.0), words, WHITE, false);
        }
        let color = match ink {
            Ink::Plain | Ink::Hint => BLACK,
            Ink::Picked => WHITE,
            Ink::Off | Ink::Faded => SHADOW,
        };
        self.face.write(painter, at, words, color, false);
    }

    fn window(&self, painter: &Painter, all: Rect, _: Scene) {
        block(painter, all, FACE);
        frame(painter, all, FACE, DARK);
        frame(painter, all.shrink(1.0), WHITE, SHADOW);
    }

    fn caption(&self, painter: &Painter, bar: Rect, name: &str, about: &str, active: bool) {
        let (from, to) = if active { (NAVY, SKY) } else { (SHADOW, Color32::from_rgb(192, 192, 192)) };
        let mut mesh = Mesh::default();
        for (at, color) in [(bar.left_top(), from), (bar.right_top(), to), (bar.right_bottom(), to), (bar.left_bottom(), from)] {
            mesh.colored_vertex(at, color);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(Shape::mesh(mesh));
        stamp(painter, bar.min + vec2(2.0, 1.0), &PICTURE, paint);
        self.face.write(painter, bar.min + vec2(21.0, 2.0), &format!("{name} - {about}"), if active { WHITE } else { FACE }, true);
    }

    fn lamp_area(&self, bar: Rect, index: usize) -> Rect {
        Rect::from_min_size(pos2(bar.right() - [52.0, 36.0, 18.0][index], bar.top() + 2.0), vec2(16.0, 14.0))
    }

    fn lamp(&self, painter: &Painter, area: Rect, lamp: Lamp, feel: Feel) {
        let (picture, inset): (&[&str], Vec2) = match lamp {
            Lamp::Minimize => (&SHRINK, vec2(4.0, 9.0)),
            Lamp::Maximize => (&GROW, vec2(3.0, 2.0)),
            Lamp::Restore => (&RESTORE, vec2(3.0, 2.0)),
            Lamp::Close => (&CLOSE, vec2(4.0, 3.0)),
        };
        raised(painter, area);
        if feel.down {
            frame(painter, area, DARK, WHITE);
            frame(painter, area.shrink(1.0), SHADOW, FACE);
        }
        stamp(painter, area.min + inset + nudge(feel.down), picture, solid(BLACK));
    }

    fn grip(&self, painter: &Painter, area: Rect) {
        let corner = area.max - vec2(1.0, 1.0);
        let mut mesh = Mesh::default();
        for line in 0..3 {
            for step in 0..(4 * line + 4) {
                for (shift, color) in [(0, WHITE), (1, SHADOW), (2, SHADOW)] {
                    let (x, y) = (step, 4 * line + 3 - step - shift);
                    if y >= 0 {
                        mesh.add_colored_rect(Rect::from_min_size(corner - vec2(1.0 + x as f32, 1.0 + y as f32), Vec2::splat(1.0)), color);
                    }
                }
            }
        }
        painter.add(Shape::mesh(mesh));
    }

    fn tab_areas(&self, area: Rect, titles: &[&str]) -> Vec<Rect> {
        let mut left = area.left() + 2.0;
        let place = |title: &&str| {
            let tab = Rect::from_min_size(pos2(left, area.top() + 2.0), vec2(self.width(title) + 14.0, 18.0));
            left = tab.right();
            tab
        };
        titles.iter().map(place).collect()
    }

    fn tabs(&self, painter: &Painter, area: Rect, strip: Strip) {
        let Strip { places, titles, chosen, .. } = strip;
        raised(painter, area.with_min_y(area.top() + self.metrics.strip));
        for index in (0..titles.len()).filter(|i| *i != chosen).chain([chosen]) {
            let main = index == chosen;
            let mut tab = places[index];
            if main {
                tab = Rect::from_min_max(tab.min - vec2(2.0, 2.0), tab.max + vec2(2.0, 1.0));
            }
            let (min, max) = (tab.min, tab.max);
            let part = |a: Pos2, b: Pos2, color| block(painter, Rect::from_min_max(a, b), color);
            part(min + vec2(1.0, 1.0), pos2(max.x - 1.0, max.y), FACE);
            part(min + vec2(0.0, 2.0), pos2(min.x + 1.0, max.y), WHITE);
            part(min + vec2(1.0, 1.0), min + vec2(2.0, 2.0), WHITE);
            part(min + vec2(2.0, 0.0), pos2(max.x - 2.0, min.y + 1.0), WHITE);
            part(pos2(max.x - 2.0, min.y + 1.0), pos2(max.x - 1.0, min.y + 2.0), DARK);
            part(pos2(max.x - 1.0, min.y + 2.0), max, DARK);
            part(pos2(max.x - 2.0, min.y + 2.0), pos2(max.x - 1.0, max.y), SHADOW);
            self.face.write(painter, places[index].min + vec2(7.0, if main { 1.0 } else { 3.0 }), titles[index], BLACK, false);
        }
    }

    fn group(&self, painter: &Painter, area: Rect, title: &str, on: bool) {
        let edge = Rect::from_min_max(area.min + vec2(0.0, 6.0), area.max);
        frame(painter, edge.translate(vec2(1.0, 1.0)), WHITE, WHITE);
        frame(painter, edge, SHADOW, SHADOW);
        block(painter, Rect::from_min_size(area.min + vec2(7.0, 0.0), vec2(self.width(title) + 5.0, LINE)), FACE);
        self.write(painter, area.min + vec2(9.0, 0.0), title, f32::INFINITY, ink(on));
    }

    fn button(&self, painter: &Painter, area: Rect, words: &str, part: Part, feel: Feel) {
        let mut body = area;
        if feel.on && (part == Part::Find || feel.focus || feel.down) {
            frame(painter, area, BLACK, BLACK);
            body = area.shrink(1.0);
        }
        if feel.down {
            block(painter, body, FACE);
            frame(painter, body, SHADOW, SHADOW);
        } else {
            raised(painter, body);
        }
        let at = pos2(area.center().x - self.width(words) / 2.0, area.center().y - 7.0) + nudge(feel.down);
        self.write(painter, at.floor(), words, f32::INFINITY, ink(feel.on));
        if feel.focus {
            dotted(painter, area.shrink(4.0));
        }
    }

    fn mark_size(&self, words: &str, tag: Option<Tag>) -> Vec2 {
        vec2(self.width(words) + 21.0 + if tag.is_some() { SWATCH } else { 0.0 }, 16.0)
    }

    fn swatch(&self, painter: &Painter, left: Pos2, tag: Tag, on: bool) -> f32 {
        let spot = Rect::from_min_size(left + vec2(0.0, 3.0), Vec2::splat(8.0));
        block(painter, spot, if on { BLACK } else { SHADOW });
        block(painter, spot.shrink(1.0), if on { shade(tag) } else { FACE });
        SWATCH
    }

    fn check(&self, painter: &Painter, area: Rect, words: &str, tag: Option<Tag>, on: bool, feel: Feel) {
        let spot = Rect::from_min_size(area.min + vec2(0.0, 1.0), Vec2::splat(13.0));
        sunken(painter, spot, if feel.on && !feel.down { WHITE } else { FACE });
        if on {
            stamp(painter, spot.min + vec2(3.0, 3.0), &TICK, solid(if feel.on { BLACK } else { SHADOW }));
        }
        self.mark(painter, area, words, tag, feel);
    }

    fn radio(&self, painter: &Painter, area: Rect, words: &str, on: bool, feel: Feel) {
        let spot = area.min + vec2(0.0, 2.0);
        stamp(painter, spot, &RING, |letter| match letter {
            's' => Some(SHADOW),
            'd' => Some(DARK),
            'w' => Some(WHITE),
            'l' => Some(FACE),
            'o' => Some(if feel.on && !feel.down { WHITE } else { FACE }),
            _ => None,
        });
        if on {
            stamp(painter, spot + vec2(4.0, 4.0), &[".##.", "####", "####", ".##."], solid(if feel.on { BLACK } else { SHADOW }));
        }
        self.mark(painter, area, words, None, feel);
    }

    fn well(&self, painter: &Painter, area: Rect, feel: Feel) {
        sunken(painter, area, if feel.on { WHITE } else { FACE });
    }

    fn picked(&self, painter: &Painter, area: Rect) {
        block(painter, area, NAVY);
    }

    fn caret(&self, painter: &Painter, at: Pos2) {
        block(painter, Rect::from_min_size(at, vec2(1.0, LINE)), BLACK);
    }

    fn arrow(&self, painter: &Painter, area: Rect, way: Way, small: bool, feel: Feel) {
        raised(painter, area);
        if feel.down {
            flat(painter, area);
        }
        let rows: &[&str] = match (way, small) {
            (Way::Up, true) => &SMALL_UP,
            (Way::Down, true) => &SMALL_DOWN,
            (Way::Up, false) => &UP,
            (Way::Down, false) => &DOWN,
        };
        let size = vec2(rows[0].len() as f32, rows.len() as f32);
        let at = (area.center() - size / 2.0 + nudge(feel.down)).floor();
        if !feel.on {
            stamp(painter, at + vec2(1.0, 1.0), rows, solid(WHITE));
        }
        stamp(painter, at, rows, solid(if feel.on { BLACK } else { SHADOW }));
    }

    fn chooser(&self, painter: &Painter, area: Rect, knob: Rect, words: &str, open: bool, feel: Feel) {
        self.well(painter, area, feel);
        raised(painter, knob);
        if open {
            flat(painter, knob);
        }
        if !feel.on {
            stamp(painter, (knob.center() - vec2(2.5, 1.0)).floor(), &DOWN, solid(WHITE));
        }
        stamp(painter, (knob.center() - vec2(3.5, 2.0)).floor(), &DOWN, solid(if feel.on { BLACK } else { SHADOW }));
        let well = Rect::from_min_max(area.min + vec2(3.0, 3.0), pos2(knob.left() - 1.0, area.bottom() - 3.0));
        let lit = feel.focus && !open;
        if lit {
            block(painter, well, NAVY);
            dotted(painter, well);
        }
        let shade = if !feel.on { Ink::Off } else if lit { Ink::Picked } else { Ink::Plain };
        self.write(painter, area.min + vec2(5.0, (area.height() / 2.0 - 7.0).floor()), words, well.width() - 4.0, shade);
    }

    fn drop(&self, painter: &Painter, area: Rect) {
        block(painter, area, WHITE);
        frame(painter, area, BLACK, BLACK);
    }

    fn sheet(&self, painter: &Painter, area: Rect, _: bool, on: bool) {
        sunken(painter, area, if on { WHITE } else { FACE });
    }

    fn line(&self, painter: &Painter, area: Rect, picked: bool, _: bool) {
        if picked {
            block(painter, area, NAVY);
        }
    }

    fn head(&self, painter: &Painter, area: Rect, name: &str, backwards: Option<bool>, feel: Feel) {
        raised(painter, area);
        if feel.down {
            flat(painter, area);
        }
        self.write(painter, area.min + vec2(6.0, 2.0) + nudge(feel.down), name, f32::INFINITY, Ink::Plain);
        if let Some(backwards) = backwards {
            let left = area.left() + 11.0 + self.width(name);
            stamp(painter, pos2(left, area.top() + 7.0), if backwards { &DOWN } else { &UP }, solid(SHADOW));
        }
    }

    fn corner(&self, painter: &Painter, area: Rect) {
        raised(painter, area);
    }

    fn cell(&self, painter: &Painter, at: Pos2, cell: Cell) {
        let Cell { words, tag, room, picked, .. } = cell;
        let shift = tag.map_or(0.0, |tag| self.swatch(painter, at, tag, true));
        self.write(painter, at + vec2(shift, 0.0), words, room - shift, if picked { Ink::Picked } else { Ink::Plain });
    }

    fn track(&self, painter: &Painter, area: Rect) {
        self.face.dither(painter, area);
    }

    fn thumb(&self, painter: &Painter, area: Rect, _: Feel) {
        raised(painter, area);
    }

    fn pane(&self, painter: &Painter, area: Rect, _: usize, words: &str) {
        frame(painter, area, SHADOW, WHITE);
        self.write(painter, area.min + vec2(4.0, 3.0), words, area.width() - 8.0, Ink::Plain);
    }

    fn tip(&self, painter: &Painter, area: Rect, lines: &[Tagged]) {
        block(painter, area, TIP);
        frame(painter, area, BLACK, BLACK);
        for (row, (words, _)) in lines.iter().enumerate() {
            self.write(painter, area.min + vec2(4.0, 2.0 + row as f32 * LINE), words, f32::INFINITY, Ink::Plain);
        }
    }
}
