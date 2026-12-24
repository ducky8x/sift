use crate::lettering::{LINE, Lettering};
use eframe::egui::{self, Color32, Event, EventFilter, Id, Key, Mesh, Order, Painter, Pos2, Rect, Response, Role, Sense, Shape, Ui, Vec2, WidgetInfo, pos2, vec2};
use std::time::{Duration, Instant};

pub const FACE: Color32 = Color32::from_rgb(212, 208, 200);
pub const WHITE: Color32 = Color32::WHITE;
pub const SHADOW: Color32 = Color32::from_rgb(128, 128, 128);
pub const DARK: Color32 = Color32::from_rgb(64, 64, 64);
pub const BLACK: Color32 = Color32::BLACK;
pub const NAVY: Color32 = Color32::from_rgb(10, 36, 106);
pub const TIP: Color32 = Color32::from_rgb(255, 255, 225);

pub const BAR: f32 = 16.0;
pub const ROW: f32 = 14.0;
const DROP_ROWS: i32 = 12;

const TICK: [&str; 7] = ["......#", ".....##", "#...###", "##.###.", "#####..", ".###...", "..#...."];
const RING: [&str; 12] = [
    "....ssss....", "..ssddddss..", ".sddoooooow.", ".sdooooooow.", "sdoooooooolw", "sdoooooooolw", "sdoooooooolw", "sdoooooooolw", ".sdoooooolw.", ".sloooooolw.", "..wwllllww..", "....wwww....",
];
const DOWN: [&str; 4] = ["#######", ".#####.", "..###..", "...#..."];
const UP: [&str; 4] = ["...#...", "..###..", ".#####.", "#######"];
const SMALL_DOWN: [&str; 3] = ["#####", ".###.", "..#.."];
const SMALL_UP: [&str; 3] = ["..#..", ".###.", "#####"];

pub fn block(painter: &Painter, area: Rect, color: Color32) {
    let mut mesh = Mesh::default();
    mesh.add_colored_rect(area, color);
    painter.add(Shape::mesh(mesh));
}

pub fn frame(painter: &Painter, area: Rect, upper: Color32, lower: Color32) {
    let mut mesh = Mesh::default();
    let (min, max) = (area.min, area.max);
    mesh.add_colored_rect(Rect::from_min_max(min, pos2(max.x - 1.0, min.y + 1.0)), upper);
    mesh.add_colored_rect(Rect::from_min_max(min, pos2(min.x + 1.0, max.y - 1.0)), upper);
    mesh.add_colored_rect(Rect::from_min_max(pos2(min.x, max.y - 1.0), max), lower);
    mesh.add_colored_rect(Rect::from_min_max(pos2(max.x - 1.0, min.y), max), lower);
    painter.add(Shape::mesh(mesh));
}

pub fn raised(painter: &Painter, area: Rect) {
    block(painter, area, FACE);
    frame(painter, area, WHITE, DARK);
    frame(painter, area.shrink(1.0), FACE, SHADOW);
}

pub fn sunken(painter: &Painter, area: Rect, fill: Color32) {
    block(painter, area, fill);
    frame(painter, area, SHADOW, WHITE);
    frame(painter, area.shrink(1.0), DARK, FACE);
}

pub fn stamp(painter: &Painter, at: Pos2, rows: &[&str], color: impl Fn(char) -> Option<Color32>) {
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

pub fn solid(color: Color32) -> impl Fn(char) -> Option<Color32> {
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

fn repeats(context: &egui::Context, response: &Response) -> bool {
    let key = response.id.with("next");
    if !response.is_pointer_button_down_on() {
        context.data_mut(|d| d.remove::<Instant>(key));
        return false;
    }
    let now = Instant::now();
    let next: Option<Instant> = context.data(|d| d.get_temp(key));
    context.request_repaint_after(Duration::from_millis(40));
    if next.is_some_and(|at| now < at) {
        return false;
    }
    let pause = Duration::from_millis(if next.is_none() { 400 } else { 40 });
    context.data_mut(|d| d.insert_temp(key, now + pause));
    true
}

#[derive(Clone, Default)]
struct Typing {
    words: String,
    fresh: bool,
}

pub struct Board<'a> {
    pub ui: &'a mut Ui,
    pub face: &'a Lettering,
    pub origin: Pos2,
    pub enabled: bool,
}

impl Board<'_> {
    pub fn area(&self, x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect::from_min_size(self.origin + vec2(x, y), vec2(width, height))
    }

    pub fn touch(&self, name: &str, area: Rect, sense: Sense) -> Response {
        self.ui.interact(area, Id::unique(("sift", name)), if self.enabled { sense } else { Sense::hover() })
    }

    pub fn write(&self, at: Pos2, words: &str) {
        self.write_in(at, words, BLACK);
    }

    pub fn write_in(&self, at: Pos2, words: &str, color: Color32) {
        if !self.enabled {
            self.face.write(self.ui.painter(), at + vec2(1.0, 1.0), words, WHITE, false);
        }
        self.face.write(self.ui.painter(), at, words, if self.enabled { color } else { SHADOW }, false);
    }

    pub fn label(&self, x: f32, y: f32, words: &str) {
        self.write(self.origin + vec2(x, y), words);
    }

    pub fn group(&self, area: Rect, title: &str) {
        let edge = Rect::from_min_max(area.min + vec2(0.0, 6.0), area.max);
        frame(self.ui.painter(), edge.translate(vec2(1.0, 1.0)), WHITE, WHITE);
        frame(self.ui.painter(), edge, SHADOW, SHADOW);
        let width = self.face.width(title, false);
        block(self.ui.painter(), Rect::from_min_size(area.min + vec2(7.0, 0.0), vec2(width + 5.0, LINE)), FACE);
        self.write(area.min + vec2(9.0, 0.0), title);
    }

    pub fn button(&self, area: Rect, words: &str, main: bool) -> bool {
        let response = self.touch(words, area, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, self.enabled, words));
        let painter = self.ui.painter();
        let (down, focused) = (response.is_pointer_button_down_on() && response.hovered(), response.has_focus());
        let mut body = area;
        if self.enabled && (main || focused || down) {
            frame(painter, area, BLACK, BLACK);
            body = area.shrink(1.0);
        }
        if down {
            block(painter, body, FACE);
            frame(painter, body, SHADOW, SHADOW);
        } else {
            raised(painter, body);
        }
        let width = self.face.width(words, false);
        let nudge = if down { 1.0 } else { 0.0 };
        self.write(pos2(area.center().x - width / 2.0 + nudge, area.center().y - 7.0 + nudge).floor(), words);
        if focused {
            dotted(painter, area.shrink(4.0));
        }
        response.clicked()
    }

    fn caption(&self, response: &Response, at: Pos2, words: &str) {
        self.write(at, words);
        if response.has_focus() {
            dotted(self.ui.painter(), Rect::from_min_size(at - vec2(2.0, 0.0), vec2(self.face.width(words, false) + 4.0, LINE + 1.0)));
        }
    }

    pub fn check(&self, x: f32, y: f32, words: &str, on: &mut bool) {
        let area = self.area(x, y, self.face.width(words, false) + 21.0, 16.0);
        let response = self.touch(words, area, Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::CheckBox, self.enabled, *on, words));
        let spot = Rect::from_min_size(area.min + vec2(0.0, 1.0), Vec2::splat(13.0));
        let idle = self.enabled && !(response.is_pointer_button_down_on() && response.hovered());
        sunken(self.ui.painter(), spot, if idle { WHITE } else { FACE });
        if response.clicked() {
            *on = !*on;
        }
        if *on {
            stamp(self.ui.painter(), spot.min + vec2(3.0, 3.0), &TICK, solid(if self.enabled { BLACK } else { SHADOW }));
        }
        self.caption(&response, area.min + vec2(18.0, 1.0), words);
    }

    pub fn radio(&self, x: f32, y: f32, words: &str, on: bool) -> bool {
        let area = self.area(x, y, self.face.width(words, false) + 21.0, 16.0);
        let response = self.touch(words, area, Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, self.enabled, on, words));
        let spot = area.min + vec2(0.0, 2.0);
        let idle = self.enabled && !(response.is_pointer_button_down_on() && response.hovered());
        stamp(self.ui.painter(), spot, &RING, |letter| match letter {
            's' => Some(SHADOW),
            'd' => Some(DARK),
            'w' => Some(WHITE),
            'l' => Some(FACE),
            'o' => Some(if idle { WHITE } else { FACE }),
            _ => None,
        });
        if on {
            stamp(self.ui.painter(), spot + vec2(4.0, 4.0), &[".##.", "####", "####", ".##."], solid(if self.enabled { BLACK } else { SHADOW }));
        }
        self.caption(&response, area.min + vec2(18.0, 1.0), words);
        response.clicked()
    }

    fn arrow(&self, name: &str, area: Rect, rows: &[&str]) -> Response {
        let response = self.touch(name, area, Sense::drag());
        let down = response.is_pointer_button_down_on() && response.hovered();
        let painter = self.ui.painter();
        raised(painter, area);
        if down {
            frame(painter, area, SHADOW, SHADOW);
            frame(painter, area.shrink(1.0), FACE, FACE);
        }
        let size = vec2(rows[0].len() as f32, rows.len() as f32);
        let at = (area.center() - size / 2.0 + if down { vec2(1.0, 1.0) } else { Vec2::ZERO }).floor();
        if !self.enabled {
            stamp(painter, at + vec2(1.0, 1.0), rows, solid(WHITE));
        }
        stamp(painter, at, rows, solid(if self.enabled { BLACK } else { SHADOW }));
        response
    }

    pub fn spin(&mut self, name: &str, area: Rect, value: &mut i32, low: i32, high: i32, step: i32) {
        let field = self.touch(name, area.with_max_x(area.right() - BAR), Sense::click());
        field.widget_info(|| WidgetInfo::slider(self.enabled, *value as f64, name));
        let context = self.ui.ctx().clone();
        let id = field.id;
        if field.clicked() || field.is_pointer_button_down_on() && !field.has_focus() {
            field.request_focus();
        }
        if field.gained_focus() {
            context.data_mut(|d| d.insert_temp(id, Typing { words: value.to_string(), fresh: true }));
        }
        let mut move_by = 0;
        if field.has_focus() {
            context.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { vertical_arrows: true, horizontal_arrows: true, ..Default::default() }));
            let mut typing: Typing = context.data(|d| d.get_temp(id)).unwrap_or(Typing { words: value.to_string(), fresh: true });
            let events = context.input(|i| i.events.clone());
            for event in events {
                match event {
                    Event::Text(words) => {
                        for digit in words.chars().filter(char::is_ascii_digit) {
                            if std::mem::take(&mut typing.fresh) {
                                typing.words.clear();
                            }
                            if typing.words.len() < 3 {
                                typing.words.push(digit);
                            }
                        }
                    }
                    Event::Key { key: Key::Backspace, pressed: true, .. } => {
                        if std::mem::take(&mut typing.fresh) {
                            typing.words.clear();
                        }
                        typing.words.pop();
                    }
                    Event::Key { key: Key::ArrowUp, pressed: true, .. } => move_by += step,
                    Event::Key { key: Key::ArrowDown, pressed: true, .. } => move_by -= step,
                    _ => {}
                }
            }
            *value = typing.words.parse().unwrap_or(low).clamp(low, high);
            context.data_mut(|d| d.insert_temp(id, typing));
        }
        let buttons = Rect::from_min_max(pos2(area.right() - BAR - 2.0, area.top() + 2.0), area.max - vec2(2.0, 2.0));
        sunken(self.ui.painter(), area, if self.enabled { WHITE } else { FACE });
        let half = (buttons.height() / 2.0).floor();
        let up = self.arrow(&format!("{name} up"), buttons.with_max_y(buttons.top() + half), &SMALL_UP);
        let down = self.arrow(&format!("{name} down"), buttons.with_min_y(buttons.top() + half), &SMALL_DOWN);
        move_by += step * (repeats(&context, &up) as i32 - repeats(&context, &down) as i32);
        if move_by != 0 {
            *value = ((*value + move_by).div_euclid(step) * step).clamp(low, high);
            context.data_mut(|d| d.insert_temp(id, Typing { words: value.to_string(), fresh: true }));
        }
        let typing: Option<Typing> = field.has_focus().then(|| context.data(|d| d.get_temp(id))).flatten();
        let words = typing.as_ref().map_or(value.to_string(), |t| t.words.clone());
        let at = area.min + vec2(5.0, (area.height() / 2.0 - 7.0).floor());
        let width = self.face.width(&words, false);
        match typing {
            Some(Typing { fresh: true, .. }) => {
                block(self.ui.painter(), Rect::from_min_size(at, vec2(width, LINE)), NAVY);
                self.write_in(at, &words, WHITE);
            }
            other => {
                self.write(at, &words);
                if other.is_some() && context.input(|i| i.time).fract() < 0.5 {
                    block(self.ui.painter(), Rect::from_min_size(at + vec2(width, 0.0), vec2(1.0, LINE)), BLACK);
                }
            }
        }
        if field.has_focus() {
            context.request_repaint_after(Duration::from_millis(250));
        }
    }

    pub fn scrollbar(&mut self, name: &str, area: Rect, top: &mut i32, total: i32, shown: i32) {
        let most = (total - shown).max(0);
        let enabled = std::mem::replace(&mut self.enabled, most > 0);
        let context = &self.ui.ctx().clone();
        let up = self.arrow(&format!("{name} up"), area.with_max_y(area.top() + BAR), &UP);
        let down = self.arrow(&format!("{name} down"), area.with_min_y(area.bottom() - BAR), &DOWN);
        *top += repeats(context, &down) as i32 - repeats(context, &up) as i32;
        let track = Rect::from_min_max(area.min + vec2(0.0, BAR), area.max - vec2(0.0, BAR));
        let gutter = self.touch(&format!("{name} track"), track, Sense::click_and_drag());
        self.face.dither(self.ui.painter(), track);
        if most > 0 {
            let height = (track.height() * shown as f32 / total as f32).max(8.0).round();
            let room = track.height() - height;
            let place = |top: i32| Rect::from_min_size(pos2(track.left(), (track.top() + room * top as f32 / most as f32).round()), vec2(track.width(), height));
            let key = gutter.id.with("grip");
            if let Some(at) = gutter.interact_pointer_pos() {
                if gutter.drag_started() || gutter.clicked() {
                    let thumb = place((*top).clamp(0, most));
                    let from = context.input(|i| i.pointer.press_origin()).unwrap_or(at);
                    if thumb.contains(from) {
                        context.data_mut(|d| d.insert_temp(key, from.y - thumb.top()));
                    } else {
                        context.data_mut(|d| d.remove::<f32>(key));
                        *top += if from.y < thumb.top() { -shown } else { shown };
                    }
                }
                if let Some(grip) = context.data(|d| d.get_temp::<f32>(key)).filter(|_| gutter.dragged() && room > 0.0) {
                    *top = ((at.y - grip - track.top()) / room * most as f32).round() as i32;
                }
            }
            *top = (*top).clamp(0, most);
            raised(self.ui.painter(), place(*top));
        }
        *top = (*top).clamp(0, most);
        self.enabled = enabled;
    }

    pub fn wheel(&self, name: &str, area: Rect, top: &mut i32) {
        if !self.ui.rect_contains_pointer(area) {
            return;
        }
        let key = Id::unique(("wheel", name));
        let context = self.ui.ctx();
        let turned = context.input(|i| i.smooth_scroll_delta().y) + context.data(|d| d.get_temp::<f32>(key)).unwrap_or(0.0);
        let rows = (turned / ROW).trunc();
        *top -= rows as i32;
        context.data_mut(|d| d.insert_temp(key, turned - rows * ROW));
    }

    pub fn combo(&mut self, name: &str, area: Rect, options: &[String], chosen: &mut usize) -> bool {
        let before = *chosen;
        let context = self.ui.ctx().clone();
        let response = self.touch(name, area, Sense::click());
        let current = options.get(*chosen).cloned().unwrap_or_default();
        response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, self.enabled, format!("{name} {current}")));
        let key = Id::unique("open list");
        let mut open = context.data(|d| d.get_temp::<Id>(key)) == Some(response.id);
        let was_open = open;
        if response.clicked() {
            open = !open;
            response.request_focus();
            context.data_mut(|d| d.insert_temp(response.id, *chosen as i32 - DROP_ROWS / 2));
        }
        if response.has_focus() {
            context.memory_mut(|m| m.set_focus_lock_filter(response.id, EventFilter { vertical_arrows: true, ..Default::default() }));
            let (moved, typed) = context.input(|i| {
                let typed = i.events.iter().find_map(|e| if let Event::Text(words) = e { words.trim().to_lowercase().chars().next() } else { None });
                (i.num_presses(Key::ArrowDown) as i32 - i.num_presses(Key::ArrowUp) as i32, typed)
            });
            *chosen = (*chosen as i32 + moved).clamp(0, options.len() as i32 - 1) as usize;
            if let Some(letter) = typed {
                let starts = |i: &usize| options[*i].to_lowercase().starts_with(letter);
                if let Some(next) = (*chosen + 1..options.len()).chain(0..*chosen).find(starts) {
                    *chosen = next;
                }
            }
        }
        let painter = self.ui.painter();
        sunken(painter, area, if self.enabled { WHITE } else { FACE });
        let knob = Rect::from_min_max(pos2(area.right() - BAR - 2.0, area.top() + 2.0), area.max - vec2(2.0, 2.0));
        raised(painter, knob);
        if open {
            frame(painter, knob, SHADOW, SHADOW);
            frame(painter, knob.shrink(1.0), FACE, FACE);
        }
        if !self.enabled {
            stamp(painter, (knob.center() - vec2(2.5, 1.0)).floor(), &DOWN, solid(WHITE));
        }
        stamp(painter, (knob.center() - vec2(3.5, 2.0)).floor(), &DOWN, solid(if self.enabled { BLACK } else { SHADOW }));
        let well = Rect::from_min_max(area.min + vec2(3.0, 3.0), pos2(knob.left() - 1.0, area.bottom() - 3.0));
        let lit = response.has_focus() && !open;
        if lit {
            block(painter, well, NAVY);
            dotted(painter, well);
        }
        let shown = options.get(*chosen).map_or("", String::as_str);
        self.write_in(area.min + vec2(5.0, (area.height() / 2.0 - 7.0).floor()), &self.face.fit(shown, well.width() - 4.0), if lit { WHITE } else { BLACK });
        if open && self.enabled {
            let rows = (options.len() as i32).min(DROP_ROWS);
            let list = Rect::from_min_size(area.left_bottom(), vec2(area.width(), rows as f32 * LINE + 2.0));
            let mut top: i32 = context.data(|d| d.get_temp(response.id)).unwrap_or(0);
            let picked = egui::Area::new(response.id.with("list")).order(Order::Foreground).fixed_pos(list.min).constrain(false).show(&context, |ui| {
                let _ = ui.allocate_rect(list, Sense::click_and_drag());
                let mut drop = Board { ui, face: self.face, origin: list.min, enabled: true };
                block(drop.ui.painter(), list, WHITE);
                frame(drop.ui.painter(), list, BLACK, BLACK);
                let mut inside = list.shrink(1.0);
                drop.wheel(name, list, &mut top);
                if options.len() as i32 > rows {
                    drop.scrollbar(&format!("{name} list"), inside.with_min_x(inside.right() - BAR), &mut top, options.len() as i32, rows);
                    inside.max.x -= BAR;
                }
                top = top.clamp(0, options.len() as i32 - rows);
                let over = context.pointer_latest_pos().filter(|at| inside.contains(*at)).map(|at| top as usize + ((at.y - inside.top()) / LINE) as usize);
                let hot = over.unwrap_or(*chosen);
                for row in 0..rows as usize {
                    let index = top as usize + row;
                    let Some(words) = options.get(index) else { break };
                    let line = Rect::from_min_size(inside.min + vec2(0.0, row as f32 * LINE), vec2(inside.width(), LINE));
                    if index == hot {
                        block(drop.ui.painter(), line, NAVY);
                    }
                    drop.write_in(line.min + vec2(3.0, 0.0), &self.face.fit(words, line.width() - 4.0), if index == hot { WHITE } else { BLACK });
                }
                over.filter(|i| *i < options.len() && context.input(|i| i.pointer.primary_released()))
            });
            context.data_mut(|d| d.insert_temp(response.id, top));
            let pressed_away = was_open && context.input(|i| i.pointer.any_pressed()) && context.pointer_latest_pos().is_some_and(|at| !list.contains(at) && !area.contains(at));
            if let Some(index) = picked.inner {
                *chosen = index;
                open = false;
            } else if pressed_away || context.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter)) {
                open = false;
            }
        }
        if open {
            context.data_mut(|d| d.insert_temp(key, response.id));
        } else if was_open {
            context.data_mut(|d| d.remove::<Id>(key));
        }
        *chosen != before
    }

    pub fn tabs(&self, area: Rect, titles: &[&str], chosen: &mut usize) {
        let painter = self.ui.painter();
        let page = area.with_min_y(area.top() + 20.0);
        raised(painter, page);
        let widths: Vec<f32> = titles.iter().map(|t| self.face.width(t, false) + 14.0).collect();
        let place = |index: usize| Rect::from_min_size(area.min + vec2(2.0 + widths[..index].iter().sum::<f32>(), 2.0), vec2(widths[index], 18.0));
        for (index, title) in titles.iter().enumerate() {
            let response = self.ui.interact(place(index), Id::unique(("tab", index)), Sense::click());
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, index == *chosen, *title));
            if response.clicked() || response.is_pointer_button_down_on() {
                *chosen = index;
            }
        }
        for index in (0..titles.len()).filter(|i| i != chosen).chain([*chosen]) {
            let main = index == *chosen;
            let mut tab = place(index);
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
            self.face.write(painter, place(index).min + vec2(7.0, if main { 1.0 } else { 3.0 }), titles[index], BLACK, false);
        }
    }

    pub fn list(&mut self, name: &str, area: Rect, lines: &[(String, bool)], chosen: &mut Option<usize>, top: &mut i32) {
        sunken(self.ui.painter(), area, if self.enabled { WHITE } else { FACE });
        let mut inside = area.shrink(2.0);
        let shown = (inside.height() / LINE) as i32;
        if lines.len() as i32 > shown {
            self.scrollbar(name, inside.with_min_x(inside.right() - BAR), top, lines.len() as i32, shown);
            inside.max.x -= BAR;
            self.wheel(name, area, top);
        }
        *top = (*top).clamp(0, (lines.len() as i32 - shown).max(0));
        for row in 0..shown as usize {
            let index = *top as usize + row;
            let Some((words, live)) = lines.get(index) else { break };
            let line = Rect::from_min_size(inside.min + vec2(0.0, row as f32 * LINE), vec2(inside.width(), LINE));
            let response = self.touch(&format!("{name} row {row}"), line, Sense::click());
            response.widget_info(|| WidgetInfo::selected(Role::Button, self.enabled, *chosen == Some(index), words));
            if response.clicked() || response.is_pointer_button_down_on() {
                *chosen = Some(index);
            }
            let picked = *chosen == Some(index) && self.enabled;
            if picked {
                block(self.ui.painter(), line, NAVY);
            }
            self.write_in(line.min + vec2(2.0, 0.0), &self.face.fit(words, line.width() - 4.0), if picked { WHITE } else if *live { BLACK } else { SHADOW });
        }
    }

    pub fn pane(&self, area: Rect, words: &str) {
        frame(self.ui.painter(), area, SHADOW, WHITE);
        self.face.write(self.ui.painter(), area.min + vec2(4.0, 3.0), &self.face.fit(words, area.width() - 8.0), BLACK, false);
    }

    pub fn tip(&self, id: Id, lines: &[String], at: Pos2, within: Rect) {
        let width = lines.iter().map(|l| self.face.width(l, false)).fold(0.0, f32::max) + 7.0;
        let size = vec2(width, lines.len() as f32 * LINE + 4.0);
        let corner = pos2((at.x + 2.0).min(within.right() - size.x), if at.y + 20.0 + size.y > within.bottom() { (at.y - size.y - 2.0).max(within.top()) } else { at.y + 20.0 });
        egui::Area::new(id).order(Order::Tooltip).fixed_pos(corner.round()).interactable(false).constrain(false).show(self.ui.ctx(), |ui| {
            let area = Rect::from_min_size(corner.round(), size);
            let _ = ui.allocate_rect(area, Sense::hover());
            block(ui.painter(), area, TIP);
            frame(ui.painter(), area, BLACK, BLACK);
            for (row, words) in lines.iter().enumerate() {
                self.face.write(ui.painter(), area.min + vec2(4.0, 2.0 + row as f32 * LINE), words, BLACK, false);
            }
        });
    }
}
