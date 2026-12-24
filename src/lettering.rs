use eframe::egui::{Color32, ColorImage, Context, FontDefinitions, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, HintingInstance, OutlinePen, Target};
use skrifa::{FontRef, MetadataProvider};

const SIZE: f32 = 11.0;
const SIDE: usize = 256;
const FIRST: u8 = 32;
const LAST: u8 = 126;
pub const LINE: f32 = 13.0;

const PLAIN: [&str; 6] = [
    "/System/Library/Fonts/Supplemental/Tahoma.ttf",
    "C:\\Windows\\Fonts\\tahoma.ttf",
    "/usr/share/wine/fonts/tahoma.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
];
const BOLD: [&str; 6] = [
    "/System/Library/Fonts/Supplemental/Tahoma Bold.ttf",
    "C:\\Windows\\Fonts\\tahomabd.ttf",
    "/usr/share/wine/fonts/tahomabd.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
];

#[derive(Clone, Copy)]
struct Glyph {
    source: Rect,
    offset: Vec2,
    size: Vec2,
    advance: f32,
}

pub struct Lettering {
    texture: TextureHandle,
    checker: TextureHandle,
    faces: [Vec<Glyph>; 2],
}

#[derive(Default)]
struct Outline {
    edges: Vec<[Pos2; 2]>,
    began: Pos2,
    at: Pos2,
}

impl Outline {
    fn go(&mut self, x: f32, y: f32) {
        let next = pos2(x, y);
        self.edges.push([self.at, next]);
        self.at = next;
    }
}

impl OutlinePen for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = pos2(x, y);
        self.began = self.at;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.go(x, y);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let from = self.at;
        for step in 1..=8 {
            let t = step as f32 / 8.0;
            let u = 1.0 - t;
            self.go(u * u * from.x + 2.0 * u * t * cx + t * t * x, u * u * from.y + 2.0 * u * t * cy + t * t * y);
        }
    }

    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let from = self.at;
        for step in 1..=8 {
            let t = step as f32 / 8.0;
            let u = 1.0 - t;
            let mix = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
            self.go(mix(from.x, ax, bx, x), mix(from.y, ay, by, y));
        }
    }

    fn close(&mut self) {
        self.go(self.began.x, self.began.y);
    }
}

fn spans(edges: &[[Pos2; 2]], line: f32) -> Vec<(f32, f32)> {
    let mut crossings: Vec<(f32, i32)> = edges
        .iter()
        .filter(|[a, b]| (a.y <= line) != (b.y <= line))
        .map(|[a, b]| (a.x + (line - a.y) / (b.y - a.y) * (b.x - a.x), if b.y > a.y { 1 } else { -1 }))
        .collect();
    crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut found = Vec::new();
    let (mut winding, mut left) = (0, 0.0);
    for (x, turn) in crossings {
        if winding == 0 {
            left = x;
        }
        winding += turn;
        if winding == 0 {
            found.push((left, x));
        }
    }
    found
}

fn fill(edges: &[[Pos2; 2]], left: i32, bottom: i32, width: usize, height: usize) -> Vec<bool> {
    let mut on = vec![false; width * height];
    for row in 0..height {
        for (a, b) in spans(edges, bottom as f32 + row as f32 + 0.5) {
            let (first, last) = ((a - 0.5).ceil() as i32 - left, (b - 0.5).floor() as i32 - left);
            let (first, last) = if first > last { let only = ((a + b) / 2.0).floor() as i32 - left; (only, only) } else { (first, last) };
            for x in first.max(0)..=last.min(width as i32 - 1) {
                on[row * width + x as usize] = true;
            }
        }
    }
    let turned: Vec<[Pos2; 2]> = edges.iter().map(|[a, b]| [pos2(a.y, a.x), pos2(b.y, b.x)]).collect();
    for column in 0..width {
        for (a, b) in spans(&turned, left as f32 + column as f32 + 0.5) {
            if (a - 0.5).ceil() > (b - 0.5).floor() {
                let y = (((a + b) / 2.0).floor() as i32 - bottom).clamp(0, height as i32 - 1) as usize;
                let near = [y.saturating_sub(1), y, (y + 1).min(height - 1)];
                if near.iter().all(|y| !on[y * width + column]) {
                    on[y * width + column] = true;
                }
            }
        }
    }
    on
}

fn load(places: &[&str]) -> Vec<u8> {
    places.iter().find_map(|p| std::fs::read(p).ok()).unwrap_or_else(|| {
        let spare = FontDefinitions::default();
        (*spare.font_data["Ubuntu-Light"].font).as_ref().to_vec()
    })
}

impl Lettering {
    pub fn new(context: &Context) -> Self {
        let mut pixels = vec![Color32::TRANSPARENT; SIDE * SIDE];
        let mut corner = (0, 0);
        let faces = [PLAIN, BOLD].map(|places| {
            let data = load(&places);
            let font = FontRef::new(&data).expect("a readable font");
            let size = Size::new(SIZE);
            let place = LocationRef::default();
            let outlines = font.outline_glyphs();
            let hinting = HintingInstance::new(&outlines, size, place, Target::Mono).ok();
            let widths = font.glyph_metrics(size, place);
            let ascent = font.metrics(size, place).ascent.round();
            (FIRST..=LAST)
                .map(|letter| {
                    let id = font.charmap().map(letter as char).unwrap_or_default();
                    let mut outline = Outline::default();
                    let settings = hinting.as_ref().map_or(DrawSettings::unhinted(size, place), |h| DrawSettings::hinted(h, false));
                    let drawn = outlines.get(id).and_then(|g| g.draw(settings, &mut outline).ok());
                    let advance = drawn.and_then(|d| d.advance_width).or_else(|| widths.advance_width(id)).unwrap_or(SIZE / 2.0).round();
                    let mut bounds = Rect::NOTHING;
                    outline.edges.iter().flatten().for_each(|p| bounds.extend_with(*p));
                    if !bounds.is_positive() {
                        return Glyph { source: Rect::ZERO, offset: Vec2::ZERO, size: Vec2::ZERO, advance };
                    }
                    let (left, bottom) = (bounds.left().floor() as i32, bounds.top().floor() as i32);
                    let (width, height) = ((bounds.right().ceil() as i32 - left).max(1) as usize, (bounds.bottom().ceil() as i32 - bottom).max(1) as usize);
                    let on = fill(&outline.edges, left, bottom, width, height);
                    if corner.0 + width >= SIDE {
                        corner = (0, corner.1 + 18);
                    }
                    for y in 0..height {
                        for x in 0..width {
                            if on[(height - 1 - y) * width + x] {
                                pixels[(corner.1 + y) * SIDE + corner.0 + x] = Color32::WHITE;
                            }
                        }
                    }
                    let shape = vec2(width as f32, height as f32);
                    let source = Rect::from_min_size(pos2(corner.0 as f32, corner.1 as f32) / SIDE as f32, shape / SIDE as f32);
                    corner.0 += width + 1;
                    Glyph { source, offset: vec2(left as f32, ascent - (bottom + height as i32) as f32), size: shape, advance }
                })
                .collect()
        });
        let (dark, light) = (Color32::from_rgb(212, 208, 200), Color32::WHITE);
        Lettering {
            texture: context.load_texture("letters", ColorImage::new([SIDE, SIDE], pixels), TextureOptions::NEAREST),
            checker: context.load_texture("checker", ColorImage::new([2, 2], vec![dark, light, light, dark]), TextureOptions::NEAREST_REPEAT),
            faces,
        }
    }

    fn glyphs<'a>(&'a self, words: &'a str, bold: bool) -> impl Iterator<Item = &'a Glyph> {
        words.chars().map(move |c| &self.faces[bold as usize][(if (FIRST as char..=LAST as char).contains(&c) { c as u8 } else { b'?' } - FIRST) as usize])
    }

    pub fn width(&self, words: &str, bold: bool) -> f32 {
        self.glyphs(words, bold).map(|g| g.advance).sum()
    }

    pub fn fit(&self, words: &str, room: f32) -> String {
        if self.width(words, false) <= room {
            return words.to_string();
        }
        let mut left = room - self.width("...", false);
        let kept: String = words
            .chars()
            .take_while(|c| {
                left -= self.width(c.encode_utf8(&mut [0; 4]), false);
                left >= 0.0
            })
            .collect();
        kept.trim_end().to_string() + "..."
    }

    pub fn write(&self, painter: &Painter, at: Pos2, words: &str, color: Color32, bold: bool) {
        let mut mesh = Mesh::with_texture(self.texture.id());
        let mut x = at.x.round();
        for glyph in self.glyphs(words, bold) {
            if glyph.size.x > 0.0 {
                mesh.add_rect_with_uv(Rect::from_min_size(pos2(x, at.y.round()) + glyph.offset, glyph.size), glyph.source, color);
            }
            x += glyph.advance;
        }
        painter.add(Shape::mesh(mesh));
    }

    pub fn dither(&self, painter: &Painter, area: Rect) {
        let mut mesh = Mesh::with_texture(self.checker.id());
        mesh.add_rect_with_uv(area, Rect::from_min_max((area.min.to_vec2() / 2.0).to_pos2(), (area.max.to_vec2() / 2.0).to_pos2()), Color32::WHITE);
        painter.add(Shape::mesh(mesh));
    }
}
