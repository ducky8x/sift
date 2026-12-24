use eframe::egui::{Painter, Pos2, Rect, Theme, Vec2};
use std::time::Duration;

pub const LINE: f32 = 13.0;
pub const KNOB: f32 = 16.0;

pub struct Metrics {
    pub size: Vec2,
    pub theme: Theme,
    pub edge: f32,
    pub caption: f32,
    pub gap: f32,
    pub button: Vec2,
    pub lead: f32,
    pub strip: f32,
    pub page: f32,
    pub inset: Vec2,
    pub head: f32,
    pub row: f32,
    pub item: f32,
    pub sheet: f32,
    pub digits: Vec2,
    pub indent: f32,
    pub pad: f32,
    pub sill: f32,
    pub bar: f32,
    pub nub: f32,
    pub drop: [f32; 2],
    pub tip: [f32; 3],
    pub status: f32,
    pub foot: f32,
    pub columns: [f32; 5],
    pub panes: [f32; 3],
}

#[derive(Clone, Copy, Default)]
pub struct Feel {
    pub on: bool,
    pub down: bool,
    pub over: bool,
    pub focus: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Ink {
    Plain,
    Hint,
    Off,
    Picked,
    Faded,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tag {
    Start(usize),
    Bastion(usize),
}

pub type Tagged = (String, Option<Tag>);

#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Find,
    Stop,
    Other,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Way {
    Up,
    Down,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Lamp {
    Minimize,
    Maximize,
    Restore,
    Close,
}

#[derive(Clone, Copy)]
pub struct Scene {
    pub searched: Duration,
    pub live: bool,
    pub active: bool,
    pub large: bool,
}

pub struct Strip<'a> {
    pub places: &'a [Rect],
    pub titles: &'a [&'a str],
    pub chosen: usize,
    pub over: Option<usize>,
    pub focus: Option<usize>,
}

pub struct Cell<'a> {
    pub column: usize,
    pub words: &'a str,
    pub tag: Option<Tag>,
    pub room: f32,
    pub picked: bool,
}

pub trait Skin {
    fn metrics(&self) -> &Metrics;
    fn zoom(&self, native: f32) -> f32;
    fn clear(&self) -> [f32; 4];
    fn width(&self, words: &str) -> f32;
    fn write(&self, painter: &Painter, at: Pos2, words: &str, room: f32, ink: Ink);

    fn window(&self, painter: &Painter, all: Rect, scene: Scene);
    fn caption(&self, painter: &Painter, bar: Rect, name: &str, about: &str, active: bool);
    fn lamp_area(&self, bar: Rect, index: usize) -> Rect;
    fn lamp(&self, painter: &Painter, area: Rect, lamp: Lamp, feel: Feel);
    fn grip(&self, painter: &Painter, area: Rect);

    fn tab_areas(&self, area: Rect, titles: &[&str]) -> Vec<Rect>;
    fn tabs(&self, painter: &Painter, area: Rect, strip: Strip);
    fn group(&self, painter: &Painter, area: Rect, title: &str, on: bool);
    fn button(&self, painter: &Painter, area: Rect, words: &str, part: Part, feel: Feel);
    fn mark_size(&self, words: &str, tag: Option<Tag>) -> Vec2;
    fn check(&self, painter: &Painter, area: Rect, words: &str, tag: Option<Tag>, on: bool, feel: Feel);
    fn swatch(&self, painter: &Painter, left: Pos2, tag: Tag, on: bool) -> f32;
    fn radio(&self, painter: &Painter, area: Rect, words: &str, on: bool, feel: Feel);

    fn well(&self, painter: &Painter, area: Rect, feel: Feel);
    fn picked(&self, painter: &Painter, area: Rect);
    fn caret(&self, painter: &Painter, at: Pos2);
    fn arrow(&self, painter: &Painter, area: Rect, way: Way, small: bool, feel: Feel);
    fn chooser(&self, painter: &Painter, area: Rect, knob: Rect, words: &str, open: bool, feel: Feel);
    fn drop(&self, painter: &Painter, area: Rect);

    fn sheet(&self, painter: &Painter, area: Rect, large: bool, on: bool);
    fn line(&self, painter: &Painter, area: Rect, picked: bool, over: bool);
    fn head(&self, painter: &Painter, area: Rect, name: &str, backwards: Option<bool>, feel: Feel);
    fn corner(&self, painter: &Painter, area: Rect);
    fn cell(&self, painter: &Painter, at: Pos2, cell: Cell);
    fn track(&self, painter: &Painter, area: Rect);
    fn thumb(&self, painter: &Painter, area: Rect, feel: Feel);

    fn pane(&self, painter: &Painter, area: Rect, index: usize, words: &str);
    fn tip(&self, painter: &Painter, area: Rect, lines: &[Tagged]);
}
