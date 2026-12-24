use crate::rng::Rng;
use eframe::egui::{Color32, PaintCallbackInfo, Painter, Pos2, Rect, Shape, epaint::PaintCallback};
use eframe::egui_glow::{self, CallbackFn, ShaderVersion};
use eframe::glow::{self, HasContext};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

const GAME_STARS: u64 = 10842;
const ATTEMPTS: usize = 1500;
const FOCAL: f32 = 470.0;
const PIECES: usize = 40;
const DEEPEST: usize = 5;
const SHADOW_REACH: f32 = 44.0;

#[derive(Clone, Copy)]
pub struct Sky {
    pub moon: Pos2,
    pub half: f32,
    pub sweep: f32,
    pub glow: f32,
    pub curve: f32,
}

#[derive(Clone, Copy)]
pub struct Pane {
    pub area: Rect,
    pub tab: Option<Rect>,
    pub curve: f32,
    pub tint: Color32,
    pub frost: f32,
    pub bend: f32,
    pub rim: f32,
    pub gleam: f32,
    pub lift: f32,
    pub moon: Pos2,
}

#[derive(Clone, Default)]
pub struct Glass(Arc<Mutex<Bench>>);

#[derive(Default)]
struct Bench {
    tools: Option<Tools>,
    broken: bool,
}

struct Program {
    id: glow::Program,
    knobs: HashMap<String, glow::UniformLocation>,
}

struct Layer {
    texture: glow::Texture,
    frame: glow::Framebuffer,
    size: [i32; 2],
}

struct Tools {
    empty: glow::VertexArray,
    stars: glow::VertexArray,
    points: i32,
    sky: Program,
    trail: Program,
    shrink: Program,
    spread: Program,
    pane: Program,
    deep: bool,
    layers: Vec<Layer>,
}

fn star_field() -> Vec<f32> {
    let mut random = Rng::new(GAME_STARS);
    let mut points = Vec::new();
    for _ in 0..ATTEMPTS {
        let [x, y, z] = [(); 3].map(|_| random.float() * 2.0 - 1.0);
        let size = 0.15 + random.float() * 0.1;
        let long = x * x + y * y + z * z;
        if long >= 1.0 || long <= 0.01 {
            continue;
        }
        random.double();
        let ahead = x / long.sqrt();
        if ahead < 0.42 {
            continue;
        }
        let (across, up) = (y / x, z / x);
        let polar = [across.hypot(up), up.atan2(across)];
        let grain = [size / 100.0, 0.45 + (size - 0.15) * 5.5];
        let mut quad = |ends: [[f32; 2]; 2]| {
            for (end, side) in [(0, -1.0), (0, 1.0), (1, -1.0), (1, -1.0), (0, 1.0), (1, 1.0)] {
                points.extend([polar[0], polar[1], ends[end][0], side, grain[0], grain[1], ends[end][1]]);
            }
        };
        for piece in 0..PIECES {
            quad([[piece as f32 / PIECES as f32, 0.0], [(piece + 1) as f32 / PIECES as f32, 0.0]]);
        }
        quad([[1.0, -1.0], [1.0, 1.0]]);
    }
    points
}

fn build(gl: &glow::Context, vertex: &str, fragment: &str) -> Result<Program, String> {
    let version = ShaderVersion::get(gl);
    if !version.is_new_shader_interface() {
        return Err("the graphics driver is too old".into());
    }
    let head = format!("{}{}", version.version_declaration(), if version.is_embedded() { "precision highp float;\nprecision highp int;\n" } else { "" });
    unsafe {
        let id = gl.create_program()?;
        for (kind, body) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, fragment)] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, &format!("{head}{body}"));
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(id, shader);
            gl.delete_shader(shader);
        }
        for (place, name) in ["polar", "path", "grain", "push"].into_iter().enumerate() {
            gl.bind_attrib_location(id, place as u32, name);
        }
        gl.link_program(id);
        if !gl.get_program_link_status(id) {
            return Err(gl.get_program_info_log(id));
        }
        let names = (0..gl.get_active_uniforms(id)).filter_map(|i| gl.get_active_uniform(id, i)).map(|u| u.name);
        let knobs = names.filter_map(|name| gl.get_uniform_location(id, &name).map(|place| (name, place))).collect();
        Ok(Program { id, knobs })
    }
}

impl Program {
    fn turn(&self, gl: &glow::Context, knobs: &[(&str, &[f32])]) {
        unsafe {
            gl.use_program(Some(self.id));
            for (name, values) in knobs {
                let place = self.knobs.get(*name);
                match values {
                    [x] => gl.uniform_1_f32(place, *x),
                    [x, y] => gl.uniform_2_f32(place, *x, *y),
                    [x, y, z] => gl.uniform_3_f32(place, *x, *y, *z),
                    [x, y, z, w] => gl.uniform_4_f32(place, *x, *y, *z, *w),
                    _ => {}
                }
            }
        }
    }
}

impl Tools {
    fn new(gl: &glow::Context) -> Result<Self, String> {
        let corner = include_str!("glass/corner.vert");
        let points = star_field();
        unsafe {
            let empty = gl.create_vertex_array()?;
            let stars = gl.create_vertex_array()?;
            let store = gl.create_buffer()?;
            gl.bind_vertex_array(Some(stars));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(store));
            let bytes: Vec<u8> = points.iter().flat_map(|p| p.to_ne_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
            for (place, (size, start)) in [(2, 0), (2, 8), (2, 16), (1, 24)].into_iter().enumerate() {
                gl.enable_vertex_attrib_array(place as u32);
                gl.vertex_attrib_pointer_f32(place as u32, size, glow::FLOAT, false, 28, start);
            }
            Ok(Tools {
                empty,
                stars,
                points: points.len() as i32 / 7,
                sky: build(gl, corner, include_str!("glass/sky.frag"))?,
                trail: build(gl, include_str!("glass/trail.vert"), include_str!("glass/trail.frag"))?,
                shrink: build(gl, corner, include_str!("glass/shrink.frag"))?,
                spread: build(gl, corner, include_str!("glass/spread.frag"))?,
                pane: build(gl, corner, include_str!("glass/pane.frag"))?,
                deep: !ShaderVersion::get(gl).is_embedded(),
                layers: Vec::new(),
            })
        }
    }

    fn fit(&mut self, gl: &glow::Context, screen: [i32; 2]) -> Result<(), String> {
        if self.layers.first().is_some_and(|l| l.size == screen) {
            return Ok(());
        }
        unsafe {
            for layer in self.layers.drain(..) {
                gl.delete_framebuffer(layer.frame);
                gl.delete_texture(layer.texture);
            }
            for level in 0..=DEEPEST {
                let size = screen.map(|side| (side >> level).max(1));
                let texture = gl.create_texture()?;
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                for (knob, value) in [
                    (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                    (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                    (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                ] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, knob, value as i32);
                }
                let (inner, kind) = if self.deep && level > 0 { (glow::RGBA16F, glow::HALF_FLOAT) } else { (glow::RGBA8, glow::UNSIGNED_BYTE) };
                gl.tex_image_2d(glow::TEXTURE_2D, 0, inner as i32, size[0], size[1], 0, glow::RGBA, kind, glow::PixelUnpackData::Slice(None));
                let frame = gl.create_framebuffer()?;
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
                self.layers.push(Layer { texture, frame, size });
            }
        }
        Ok(())
    }

    fn cover(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_vertex_array(Some(self.empty));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
    }

    fn pass(&self, gl: &glow::Context, program: &Program, from: usize, to: usize) {
        let (source, target) = (&self.layers[from], &self.layers[to]);
        let [width, height] = target.size.map(|s| s as f32);
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.frame));
            gl.viewport(0, 0, target.size[0], target.size[1]);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(source.texture));
        }
        let texel = source.size.map(|s| 0.5 / s as f32);
        program.turn(gl, &[("screen", &[width, height]), ("box", &[0.0, 0.0, width, height]), ("texel", &texel)]);
        self.cover(gl);
    }

    fn soften(&mut self, gl: &glow::Context, screen: [i32; 2], scale: f32, home: Option<glow::Framebuffer>) -> Result<(), String> {
        self.fit(gl, screen)?;
        let depth = if scale > 1.6 { DEEPEST } else { DEEPEST - 1 };
        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.bind_framebuffer(glow::FRAMEBUFFER, home);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.layers[0].texture));
            gl.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, 0, 0, screen[0], screen[1]);
        }
        (0..depth).for_each(|level| self.pass(gl, &self.shrink, level, level + 1));
        (1..depth).rev().for_each(|level| self.pass(gl, &self.spread, level + 1, level));
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, home);
            gl.viewport(0, 0, screen[0], screen[1]);
            gl.enable(glow::BLEND);
            gl.enable(glow::SCISSOR_TEST);
        }
        Ok(())
    }

    fn night(&self, gl: &glow::Context, sky: Sky, view: View) {
        let moon = view.spot(sky.moon);
        let moon = [moon[0], moon[1], sky.half * view.scale];
        let whole = [0.0, 0.0, view.screen[0], view.screen[1]];
        let backdrop = |part: f32| {
            self.sky.turn(gl, &[("screen", &view.screen), ("box", &whole), ("moon", &moon), ("scale", &[view.scale]), ("glow", &[sky.glow]), ("part", &[part]), ("curve", &[sky.curve * view.scale])]);
            self.cover(gl);
        };
        unsafe {
            gl.disable(glow::BLEND);
            backdrop(0.0);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE);
            self.trail.turn(gl, &[("screen", &view.screen), ("moon", &moon), ("focal", &[FOCAL * view.scale]), ("sweep", &[sky.sweep])]);
            gl.bind_vertex_array(Some(self.stars));
            gl.draw_arrays(glow::TRIANGLES, 0, self.points);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            backdrop(1.0);
            gl.blend_func(glow::ZERO, glow::SRC_ALPHA);
            backdrop(2.0);
        }
    }

    fn slab(&self, gl: &glow::Context, pane: Pane, view: View) {
        let moon = view.spot(pane.moon);
        let area = view.place(pane.area);
        let tab = pane.tab.map_or([0.0; 4], |t| view.place(t));
        let reach = if pane.lift > 0.0 { SHADOW_REACH * view.scale } else { 2.0 };
        let top = area[3].max(tab[3]);
        let outer = [area[0] - reach, area[1] - reach, area[2] + reach, top + reach];
        let tint = pane.tint.to_normalized_gamma_f32();
        unsafe {
            gl.viewport(0, 0, view.screen[0] as i32, view.screen[1] as i32);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            for (unit, layer) in [(0, &self.layers[0]), (1, &self.layers[1])] {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.bind_texture(glow::TEXTURE_2D, Some(layer.texture));
            }
            self.pane.turn(
                gl,
                &[
                    ("screen", &view.screen),
                    ("box", &outer),
                    ("area", &area),
                    ("tab", &tab),
                    ("tint", &tint),
                    ("feel", &[pane.frost, pane.bend, pane.rim, pane.gleam]),
                    ("moon", &[moon[0], moon[1], 0.0]),
                    ("curve", &[pane.curve * view.scale]),
                    ("scale", &[view.scale]),
                    ("lift", &[pane.lift]),
                ],
            );
            gl.uniform_1_i32(self.pane.knobs.get("image"), 0);
            gl.uniform_1_i32(self.pane.knobs.get("haze"), 1);
            self.cover(gl);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE0);
        }
    }
}

#[derive(Clone, Copy)]
struct View {
    screen: [f32; 2],
    scale: f32,
}

impl View {
    fn new(info: &PaintCallbackInfo) -> Self {
        View { screen: info.screen_size_px.map(|s| s as f32), scale: info.pixels_per_point }
    }

    fn spot(&self, at: Pos2) -> [f32; 2] {
        [at.x * self.scale, self.screen[1] - at.y * self.scale]
    }

    fn place(&self, area: Rect) -> [f32; 4] {
        let ([left, bottom], [right, top]) = (self.spot(area.left_bottom()), self.spot(area.right_top()));
        [left.round(), bottom.round(), right.round(), top.round()]
    }
}

fn plain(gl: &glow::Context, view: View, area: Rect, color: [f32; 4]) {
    let [left, bottom, right, top] = view.place(area).map(|v| v as i32);
    unsafe {
        gl.enable(glow::SCISSOR_TEST);
        gl.scissor(left, bottom, right - left, top - bottom);
        gl.clear_color(color[0], color[1], color[2], color[3]);
        gl.clear(glow::COLOR_BUFFER_BIT);
    }
}

impl Glass {
    fn bench(&self) -> MutexGuard<'_, Bench> {
        self.0.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    fn add(&self, painter: &Painter, area: Rect, work: impl Fn(&mut Tools, &glow::Context, View, Option<glow::Framebuffer>) -> Result<(), String> + Send + Sync + 'static, spare: Option<[f32; 4]>) {
        let glass = self.clone();
        let paint = move |info: PaintCallbackInfo, painter: &egui_glow::Painter| {
            let mut bench = glass.bench();
            let (gl, view) = (painter.gl(), View::new(&info));
            if bench.tools.is_none() && !bench.broken {
                match Tools::new(gl) {
                    Ok(tools) => bench.tools = Some(tools),
                    Err(problem) => {
                        eprintln!("sift: no glass, {problem}");
                        bench.broken = true;
                    }
                }
            }
            let done = bench.tools.as_mut().is_some_and(|tools| work(tools, gl, view, painter.intermediate_fbo()).is_ok());
            if let (false, Some(color)) = (done, spare) {
                plain(gl, view, area, color);
            }
        };
        painter.add(Shape::Callback(PaintCallback { rect: area, callback: Arc::new(CallbackFn::new(paint)) }));
    }

    pub fn sky(&self, painter: &Painter, area: Rect, sky: Sky) {
        let work = move |tools: &mut Tools, gl: &glow::Context, view: View, home| {
            let screen = view.screen.map(|s| s as i32);
            unsafe { gl.viewport(0, 0, screen[0], screen[1]) };
            tools.night(gl, sky, view);
            tools.soften(gl, screen, view.scale, home)
        };
        self.add(painter, area, work, Some([0.0, 0.0, 0.0, 1.0]));
    }

    pub fn refresh(&self, painter: &Painter, area: Rect) {
        self.add(painter, area, |tools, gl, view, home| tools.soften(gl, view.screen.map(|s| s as i32), view.scale, home), None);
    }

    pub fn pane(&self, painter: &Painter, pane: Pane) {
        let work = move |tools: &mut Tools, gl: &glow::Context, view: View, _| {
            tools.slab(gl, pane, view);
            Ok(())
        };
        self.add(painter, pane.area, work, Some([0.07, 0.08, 0.12, 1.0]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_are_the_ones_the_game_draws() {
        let points = star_field();
        let stars: Vec<&[f32]> = points.chunks(7 * 6 * (PIECES + 1)).collect();
        assert_eq!(stars.len(), 229);
        for (index, [ahead, across, up, size]) in [(0, [0.49744, 0.61042, 0.61640, 0.22100]), (1, [0.77893, 0.37020, -0.50619, 0.23904]), (199, [0.73562, 0.66196, 0.14380, 0.22979_f32])] {
            let expected = [(across / ahead).hypot(up / ahead), (up / ahead).atan2(across / ahead), size / 100.0];
            let found = [stars[index][0], stars[index][1], stars[index][4]];
            assert!(expected.iter().zip(found).all(|(a, b)| (a - b).abs() < 1e-4), "{index}: {expected:?} {found:?}");
        }
    }
}
