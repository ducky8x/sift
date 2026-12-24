use crate::engine::{Effort, Engine};
use crate::filter::{FARTHEST, Filter, Hit, LootOdds, Rule, Start};
use crate::lettering::Lettering;
use crate::loot::{BOOK, Choice};
use crate::widgets::{BAR, BLACK, Board, DARK, FACE, NAVY, ROW, SHADOW, WHITE, block, frame, raised, solid, stamp, sunken};
use eframe::egui::{self, Color32, CursorIcon, Id, Key, Mesh, Rect, Sense, Shape, Ui, Vec2, ViewportCommand, pos2, vec2};
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const SIZE: [f32; 2] = [728.0, 540.0];
const TITLE: &str = "Sift - Seed Finder for 1.16.1";
const BORDER: f32 = 4.0;
const CAPTION: f32 = 18.0;
const GAP: f32 = 8.0;
const BUTTON: Vec2 = vec2(85.0, 23.0);
const TABS: [&str; 4] = ["Start", "Chest Loot", "Nether", "Performance"];
const TAB_HEIGHT: f32 = 163.0;
const COLUMNS: [(&str, f32); 6] = [("Seed", 132.0), ("Start", 84.0), ("Distance", 66.0), ("Bastion", 82.0), ("Fortress", 66.0), ("Chest Loot", 0.0)];
const PLACES: [&str; 5] = ["Village blacksmith", "Ruined portal", "Shipwreck", "Desert temple", "Buried treasure"];
const NAMES: [&str; 5] = ["Village", "Ruined portal", "Shipwreck", "Desert temple", "Buried treasure"];
const SHORT: [&str; 5] = ["Village", "Portal", "Shipwreck", "Temple", "Treasure"];
const PLURALS: [&str; 5] = ["blacksmiths", "ruined portals", "shipwrecks", "desert temples", "buried treasures"];
const KINDS: [&str; 4] = ["Housing", "Stables", "Treasure", "Bridge"];
const PATIENCE: Duration = Duration::from_millis(150);

const CLOSE: [&str; 7] = ["##....##", ".##..##.", "..####..", "...##...", "..####..", ".##..##.", "##....##"];
const GROW: [&str; 9] = ["#########", "#########", "#.......#", "#.......#", "#.......#", "#.......#", "#.......#", "#.......#", "#########"];
const RESTORE: [&str; 9] = ["..######", "..######", "..#....#", "######.#", "######.#", "#....###", "#....#..", "#....#..", "######.."];
const SHRINK: [&str; 2] = ["######", "######"];
const LESS: [&str; 4] = ["...#...", "..###..", ".#####.", "#######"];
const MORE: [&str; 4] = ["#######", ".#####.", "..###..", "...#..."];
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
        'c' => Color32::from_rgb(166, 202, 240),
        'w' => WHITE,
        'o' => Color32::from_rgb(192, 144, 48),
        _ => return None,
    })
}

fn icon() -> egui::IconData {
    let scale = 16;
    let side = 16 * scale;
    let mut rgba = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let color = PICTURE[y / scale].chars().nth(x / scale).and_then(paint).unwrap_or(Color32::TRANSPARENT);
            rgba.extend_from_slice(&color.to_array());
        }
    }
    egui::IconData { rgba, width: side as u32, height: side as u32 }
}

pub fn open() -> eframe::Result {
    let viewport = egui::ViewportBuilder::default().with_title(TITLE).with_inner_size(SIZE).with_min_inner_size(SIZE).with_decorations(false).with_icon(icon());
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("sift", options, Box::new(|context| Ok(Box::new(App::new(&context.egui_ctx)))))
}

struct Pick {
    start: usize,
    item: usize,
    enchant: usize,
    level: i32,
    count: i32,
}

pub struct App {
    pub filter: Filter,
    pub effort: Effort,
    pub tab: usize,
    face: Rc<Lettering>,
    nether: [(bool, i32); 2],
    choices: [Vec<Choice>; 5],
    pick: Pick,
    marked: Option<usize>,
    rarity: [Option<LootOdds>; 5],
    engine: Option<Engine>,
    searched: Option<Filter>,
    hits: Vec<Hit>,
    order: (usize, bool),
    seen: u64,
    chosen: Option<i64>,
    note: Option<(String, Instant)>,
    speed: Speed,
    before: (u64, Duration),
    tops: [i32; 2],
}

#[derive(Default)]
struct Speed {
    last: Option<(Instant, u64)>,
    rate: f64,
}

impl Speed {
    fn update(&mut self, covered: u64) {
        let now = Instant::now();
        let Some((then, before)) = self.last else {
            self.last = Some((now, covered));
            return;
        };
        let passed = (now - then).as_secs_f64();
        if passed >= 0.5 {
            let fresh = (covered - before) as f64 / passed;
            self.rate = if self.rate == 0.0 { fresh } else { self.rate * 0.7 + fresh * 0.3 };
            self.last = Some((now, covered));
        }
    }
}

fn pretty(value: f64) -> String {
    for (size, name) in [(1e15, "quadrillion"), (1e12, "trillion"), (1e9, "billion"), (1e6, "million")] {
        if value >= size {
            return format!("{:.1} {name}", value / size);
        }
    }
    format!("{value:.0}")
}

fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut words = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            words.push(',');
        }
        words.push(digit);
    }
    words
}

fn rounded(count: u64) -> u64 {
    let unit = 10u64.pow(count.max(1).ilog10().saturating_sub(1));
    (count + unit / 2) / unit * unit
}

fn plural(count: usize, name: &str) -> String {
    format!("{} {name}{}", grouped(count as u64), if count == 1 { "" } else { "s" })
}

impl App {
    pub fn new(context: &egui::Context) -> Self {
        context.set_theme(egui::Theme::Light);
        let choices = Start::ALL.map(|start| BOOK.choices(start));
        let start = Start::Portal as usize;
        let sword = choices[start].iter().position(|c| BOOK.items[c.item as usize] == "golden_sword").unwrap_or(0);
        App {
            filter: Filter::default(),
            effort: Effort::Medium,
            tab: 0,
            face: Rc::new(Lettering::new(context)),
            nether: [(true, Filter::default().bastion_distance), (true, Filter::default().fortress_distance)],
            choices,
            pick: Pick { start, item: sword, enchant: 0, level: 1, count: 1 },
            marked: None,
            rarity: [None; 5],
            engine: None,
            searched: None,
            hits: Vec::new(),
            order: (usize::MAX, false),
            seen: 0,
            chosen: None,
            note: None,
            speed: Speed::default(),
            before: (0, Duration::ZERO),
            tops: [0; 2],
        }
    }

    pub fn running(&self) -> bool {
        self.engine.is_some()
    }

    fn begin(&mut self) {
        if self.searched.as_ref() != Some(&self.filter) {
            self.hits.clear();
            self.before = (0, Duration::ZERO);
            self.chosen = None;
            self.tops[1] = 0;
        }
        self.speed = Speed::default();
        self.seen = 0;
        self.note = None;
        self.searched = Some(self.filter.clone());
        self.engine = Some(Engine::start(self.filter.clone(), self.effort, self.hits.clone()));
    }

    fn halt(&mut self) {
        if let Some(mut engine) = self.engine.take() {
            engine.stop();
            self.hits = engine.shared.best();
            self.arrange();
            self.before = (self.before.0 + engine.shared.tally().found, self.before.1 + engine.began.elapsed());
        }
    }

    fn reset(&mut self) {
        let fresh = Filter::default();
        self.nether = [(true, fresh.bastion_distance), (true, fresh.fortress_distance)];
        self.filter = fresh;
        self.rarity = [None; 5];
        self.marked = None;
        self.hits.clear();
        self.searched = None;
        self.chosen = None;
        self.note = None;
        self.before = (0, Duration::ZERO);
    }

    fn refresh(&mut self) {
        let Some(engine) = &self.engine else { return };
        let tally = engine.shared.tally();
        self.speed.update(tally.covered);
        if tally.found != self.seen {
            self.seen = tally.found;
            self.hits = engine.shared.best();
            self.arrange();
        }
    }

    fn arrange(&mut self) {
        let (column, backwards) = self.order;
        let key = |h: &Hit| match column {
            0 => h.seed,
            1 => h.start as i64,
            2 => h.start_distance as i64,
            3 => h.bastion.map_or(0, |b| b.3 as i64),
            4 => h.fortress.map_or(0, |f| f.2 as i64),
            _ => h.score as i64,
        };
        if column == 5 {
            self.hits.sort_by(|a, b| a.loot.cmp(&b.loot));
        } else {
            self.hits.sort_by_key(|h| (key(h), h.score));
        }
        if backwards {
            self.hits.reverse();
        }
    }

    fn say(&mut self, words: String) {
        self.note = Some((words, Instant::now()));
    }

    fn copy(&mut self) {
        let Some(seed) = self.chosen else { return };
        let done = crate::clipboard::copy(&seed.to_string());
        self.say(if done { format!("Copied {seed}") } else { "The clipboard is not available".into() });
    }

    fn save(&mut self) {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default();
        let path = std::path::Path::new(&home).join("sift seeds.txt");
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let known: std::collections::HashSet<&str> = old.lines().filter_map(|l| l.split('\t').next()).collect();
        let fresh: Vec<String> = self.hits.iter().filter(|h| !known.contains(h.seed.to_string().as_str())).map(|h| h.line() + "\n").collect();
        let written = std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut file| file.write_all(fresh.concat().as_bytes()));
        self.say(match written {
            Ok(()) => format!("Added {} to {}", plural(fresh.len(), "seed"), path.display()),
            Err(problem) => format!("Could not save: {problem}"),
        });
    }

    fn start_page(&mut self, board: &mut Board) {
        let filter = &mut self.filter;
        board.group(board.area(10.0, 8.0, 236.0, 82.0), "Start near spawn");
        for (start, x, y) in [(0, 20.0, 26.0), (1, 20.0, 46.0), (2, 20.0, 66.0), (3, 130.0, 26.0), (4, 130.0, 46.0)] {
            board.check(x, y, NAMES[start], &mut filter.starts[start]);
        }
        board.label(268.0, 18.0, "Within");
        board.spin("Blocks of spawn", board.area(308.0, 14.0, 54.0, 21.0), &mut filter.start_distance, 16, 256, 8);
        board.label(368.0, 18.0, "blocks of spawn");
        board.label(268.0, 46.0, "At least");
        board.spin("Iron in the chests", board.area(308.0, 42.0, 54.0, 21.0), &mut filter.iron, 0, 30, 1);
        board.label(368.0, 46.0, "iron in the chests");
        board.check(268.0, 72.0, "Village has a blacksmith", &mut filter.smith);
        board.check(268.0, 92.0, "Portal can be finished and lit", &mut filter.portal_ready);
        board.label(12.0, 112.0, "Iron does not apply to ruined portals. For anything else, use the Chest Loot tab.");
    }

    fn loot_page(&mut self, board: &mut Board) {
        let places: Vec<String> = PLACES.iter().map(|p| p.to_string()).collect();
        let wide = |y: f32| (82.0, y, 168.0, 21.0);
        let spot = |board: &Board, y: f32| { let (x, y, w, h) = wide(y); board.area(x, y, w, h) };
        board.label(10.0, 14.0, "Look in:");
        let area = spot(board, 10.0);
        if board.combo("Look in", area, &places, &mut self.pick.start) {
            self.pick = Pick { start: self.pick.start, item: 0, enchant: 0, level: 1, count: 1 };
        }
        let choices = &self.choices[self.pick.start];
        let items: Vec<String> = choices.iter().map(|c| BOOK.item_label(c.item)).collect();
        board.label(10.0, 39.0, "Item:");
        let area = spot(board, 35.0);
        if board.combo("Item", area, &items, &mut self.pick.item) {
            self.pick = Pick { enchant: 0, level: 1, count: 1, ..self.pick };
        }
        let choice = &choices[self.pick.item];
        let mut enchants = vec!["(Any)".to_string()];
        enchants.extend(choice.enchants.iter().map(|e| BOOK.enchant_label(e.0)));
        let all_on = board.enabled;
        board.enabled = all_on && !choice.enchants.is_empty();
        board.label(10.0, 64.0, "Enchantment:");
        let area = spot(board, 60.0);
        if board.combo("Enchantment", area, &enchants, &mut self.pick.enchant) {
            self.pick.level = self.pick.enchant.checked_sub(1).map_or(1, |e| choice.enchants[e].1 as i32);
        }
        let magic = self.pick.enchant.checked_sub(1).map(|e| choice.enchants[e]);
        board.enabled = all_on && magic.is_some_and(|m| m.1 > 1);
        board.label(10.0, 89.0, "Level:");
        board.spin("Level", board.area(82.0, 85.0, 38.0, 21.0), &mut self.pick.level, 1, magic.map_or(1, |m| m.1 as i32), 1);
        board.label(125.0, 89.0, "or higher");
        board.enabled = all_on;
        board.label(177.0, 89.0, "Count:");
        board.spin("Count", board.area(212.0, 85.0, 38.0, 21.0), &mut self.pick.count, 1, choice.most.min(99), 1);
        if board.button(board.area(260.0, 35.0, 62.0, 23.0), "Add >", false) {
            self.add_rule();
        }
        board.enabled = all_on && self.marked.is_some_and(|m| m < self.filter.rules.len());
        if board.button(board.area(260.0, 62.0, 62.0, 23.0), "< Remove", false) {
            let gone = self.filter.rules.remove(self.marked.take().unwrap_or(0));
            self.rarity[gone.start as usize] = None;
        }
        board.enabled = all_on;
        board.label(332.0, 10.0, "Chests must contain:");
        let lines: Vec<(String, bool)> =
            self.filter.rules.iter().map(|r| (format!("{}: {}", SHORT[r.start as usize], r.label()), self.filter.starts[r.start as usize])).collect();
        let right = board.ui.max_rect().right();
        let list = Rect::from_min_max(board.origin + vec2(332.0, 26.0), pos2(right - 10.0, board.origin.y + 106.0));
        board.list("Rules", list, &lines, &mut self.marked, &mut self.tops[0]);
        let start = Start::ALL[self.pick.start];
        if self.filter.rules_for(start).next().is_some() {
            let odds = *self.rarity[self.pick.start].get_or_insert_with(|| self.filter.loot_odds(start, PATIENCE));
            let (lead, count) = match odds {
                LootOdds::About(count) => ("About", count),
                LootOdds::RarerThan(count) => ("Fewer than", count),
            };
            let words = format!("{lead} 1 in {} {} match.", grouped(rounded(count)), PLURALS[self.pick.start]);
            board.label(10.0, 115.0, &words);
        } else {
            board.label(10.0, 115.0, "Everything in the list has to be in the chests of that start.");
        }
    }

    fn add_rule(&mut self) {
        let choice = &self.choices[self.pick.start][self.pick.item];
        let start = Start::ALL[self.pick.start];
        let enchant = self.pick.enchant.checked_sub(1).map(|e| (choice.enchants[e].0, self.pick.level as u8));
        let rule = Rule { start, item: choice.item, enchant, count: self.pick.count };
        if self.filter.rules.is_empty() {
            self.filter.starts = [false; 5];
            self.say(format!("Only looking for {} now. Tick others on the Start tab.", PLURALS[self.pick.start].replace("blacksmiths", "villages")));
        }
        self.filter.starts[self.pick.start] = true;
        self.rarity[self.pick.start] = None;
        let same = |r: &Rule| r.start == start && r.item == rule.item && r.enchant.map(|e| e.0) == rule.enchant.map(|e| e.0);
        let place = self.filter.rules.iter().position(same).unwrap_or(self.filter.rules.len());
        if place == self.filter.rules.len() {
            self.filter.rules.push(rule);
        } else {
            self.filter.rules[place] = rule;
        }
        self.marked = Some(place);
    }

    fn nether_page(&mut self, board: &mut Board) {
        let all_on = board.enabled;
        for (index, (name, y)) in [("Bastion within", 12.0), ("Fortress within", 72.0)].into_iter().enumerate() {
            let (on, distance) = &mut self.nether[index];
            board.check(12.0, y, name, on);
            board.enabled = all_on && *on;
            board.spin(["Blocks to bastion", "Blocks to fortress"][index], board.area(118.0, y - 3.0, 54.0, 21.0), distance, 8, FARTHEST, 8);
            board.label(178.0, y + 1.0, "blocks of the portal");
            if index == 0 {
                for (kind, name) in KINDS.iter().enumerate() {
                    board.check(30.0 + kind as f32 * 84.0, 38.0, name, &mut self.filter.bastions[kind]);
                }
            }
            board.enabled = all_on;
        }
        self.filter.bastion_distance = if self.nether[0].0 { self.nether[0].1 } else { 0 };
        self.filter.fortress_distance = if self.nether[1].0 { self.nether[1].1 } else { 0 };
        board.check(12.0, 96.0, "No basalt deltas around the portal", &mut self.filter.no_deltas);
        board.label(12.0, 118.0, "Measured in Nether blocks from where a portal built at the start comes out.");
    }

    fn effort_page(&mut self, board: &mut Board) {
        for (index, (effort, words)) in [
            (Effort::Low, "Low: runs at low priority, for searching while you play"),
            (Effort::Medium, "Medium: leaves half of the computer free"),
            (Effort::High, "High: uses everything, for when you are away"),
        ]
        .into_iter()
        .enumerate()
        {
            let words = format!("{words} ({})", plural(effort.threads(), "thread"));
            if board.radio(12.0, 14.0 + index as f32 * 22.0, &words, self.effort == effort) {
                self.effort = effort;
            }
        }
    }

    fn results(&mut self, board: &mut Board, area: Rect) {
        let painter = board.ui.painter().clone();
        sunken(&painter, area, WHITE);
        let inside = area.shrink(2.0);
        let body = Rect::from_min_max(inside.min + vec2(0.0, 18.0), inside.max);
        let shown = (body.height() / ROW) as i32;
        let long = self.hits.len() as i32 > shown;
        let right = if long { body.right() - BAR } else { body.right() };
        let mut widths = COLUMNS.map(|c| c.1);
        widths[5] = right - inside.left() - widths.iter().sum::<f32>();
        let mut x = inside.left();
        for (index, (name, _)) in COLUMNS.iter().enumerate() {
            let head = Rect::from_min_size(pos2(x, inside.top()), vec2(widths[index], 18.0));
            let response = board.touch(name, head, Sense::click());
            let down = response.is_pointer_button_down_on() && response.hovered();
            raised(&painter, head);
            if down {
                frame(&painter, head, SHADOW, SHADOW);
                frame(&painter, head.shrink(1.0), FACE, FACE);
            }
            let nudge = if down { 1.0 } else { 0.0 };
            self.face.write(&painter, head.min + vec2(6.0 + nudge, 2.0 + nudge), name, BLACK, false);
            if self.order.0 == index {
                let left = head.left() + 11.0 + self.face.width(name, false);
                stamp(&painter, pos2(left, head.top() + 7.0), if self.order.1 { &MORE } else { &LESS }, solid(SHADOW));
            }
            if response.clicked() {
                self.order = if self.order == (index, true) { (usize::MAX, false) } else { (index, self.order.0 == index) };
                self.arrange();
                if let Some(place) = self.hits.iter().position(|h| Some(h.seed) == self.chosen) {
                    self.tops[1] = self.tops[1].clamp(place as i32 - shown + 1, place as i32);
                }
            }
            x += widths[index];
        }
        if long {
            let corner = Rect::from_min_max(pos2(right, inside.top()), pos2(inside.right(), body.top()));
            raised(&painter, corner);
            board.scrollbar("Results", Rect::from_min_max(pos2(right, body.top()), body.max), &mut self.tops[1], self.hits.len() as i32, shown);
        }
        board.wheel("Results", body, &mut self.tops[1]);
        let moved = self.arrow_keys(board.ui);
        if moved != 0 && !self.hits.is_empty() {
            let last = self.hits.len() as i32 - 1;
            let now = self.hits.iter().position(|h| Some(h.seed) == self.chosen).map_or(if moved > 0 { -1 } else { last + 1 }, |i| i as i32);
            let next = (now + moved).clamp(0, last);
            self.chosen = Some(self.hits[next as usize].seed);
            self.tops[1] = self.tops[1].clamp(next - shown + 1, next);
        }
        self.tops[1] = self.tops[1].clamp(0, (self.hits.len() as i32 - shown).max(0));
        let mut twice = false;
        for row in 0..shown as usize {
            let Some(hit) = self.hits.get(self.tops[1] as usize + row) else { break };
            let line = Rect::from_min_max(pos2(body.left(), body.top() + row as f32 * ROW), pos2(right, body.top() + (row + 1) as f32 * ROW));
            let response = board.touch(&format!("Result {row}"), line, Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Seed {}", hit.seed)));
            if response.clicked() || response.is_pointer_button_down_on() {
                self.chosen = Some(hit.seed);
                board.ui.memory_mut(|m| m.stop_text_input());
            }
            twice |= response.double_clicked();
            let picked = self.chosen == Some(hit.seed);
            if picked {
                block(&painter, line, NAVY);
            }
            let cells = [
                hit.seed.to_string(),
                NAMES[hit.start as usize].to_string(),
                hit.start_distance.to_string(),
                hit.bastion.map_or("-".into(), |b| format!("{} {}", KINDS[b.0 as usize], b.3)),
                hit.fortress.map_or("-".into(), |f| f.2.to_string()),
                hit.loot.clone(),
            ];
            let mut x = line.left();
            for (words, width) in cells.iter().zip(widths) {
                self.face.write(&painter, pos2(x + 6.0, line.top()), &self.face.fit(words, width - 10.0), if picked { WHITE } else { BLACK }, false);
                x += width;
            }
            if response.hovered() && !response.is_pointer_button_down_on() {
                let still = board.ui.input(|i| i.pointer.time_since_last_movement());
                if still > 0.5 {
                    let at = board.ui.input(|i| i.pointer.latest_pos()).unwrap_or(line.min);
                    board.tip(Id::unique("details"), &details(hit), at, board.ui.ctx().content_rect().shrink(BORDER));
                } else {
                    board.ui.ctx().request_repaint_after(Duration::from_millis(550));
                }
            }
        }
        if twice {
            self.copy();
        }
    }

    fn arrow_keys(&self, ui: &Ui) -> i32 {
        if ui.memory(|m| m.focused().is_some()) {
            return 0;
        }
        ui.input(|i| i.num_presses(Key::ArrowDown) as i32 - i.num_presses(Key::ArrowUp) as i32)
    }

    fn status(&mut self, board: &Board, area: Rect) {
        if self.note.as_ref().is_some_and(|(_, when)| when.elapsed() > Duration::from_secs(6)) {
            self.note = None;
        }
        let clock = |time: Duration| format!("{}:{:02}", time.as_secs() / 60, time.as_secs() % 60);
        let (mut time, mut found) = (self.before.1, self.before.0);
        if let Some(engine) = &self.engine {
            time += engine.began.elapsed();
            found += engine.shared.tally().found;
        }
        let main = if let Some(problem) = self.filter.problem() {
            problem.into()
        } else if let Some((words, _)) = &self.note {
            words.clone()
        } else if self.engine.is_some() {
            "Searching...".into()
        } else if self.searched.is_some() {
            format!("Stopped. {} kept", plural(self.hits.len(), "seed"))
        } else {
            "Ready".into()
        };
        let rate = if self.engine.is_some() && self.speed.rate > 0.0 { format!("{} seeds/s", pretty(self.speed.rate * 65536.0)) } else { String::new() };
        let ran = time > Duration::ZERO;
        let panes = [(128.0, rate), (88.0, if ran { format!("{} matched", grouped(found)) } else { String::new() }), (56.0, if ran { clock(time) } else { String::new() })];
        let mut right = area.right();
        for (index, (width, words)) in panes.iter().enumerate().rev() {
            let extra = if index == 2 { 14.0 } else { 0.0 };
            let pane = Rect::from_min_max(pos2(right - width - extra, area.top()), pos2(right, area.bottom()));
            board.pane(pane, words);
            right = pane.left() - 2.0;
        }
        board.pane(Rect::from_min_max(area.min, pos2(right, area.bottom())), &main);
    }

    fn grip(&self, ui: &Ui, area: Rect) {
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
        ui.painter().add(Shape::mesh(mesh));
        let response = ui.interact(Rect::from_min_max(area.max - vec2(14.0, 14.0), area.max + vec2(BORDER, BORDER)), Id::unique("grip"), Sense::drag());
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeNwSe);
        }
        if let Some(at) = response.interact_pointer_pos().filter(|_| response.dragged()) {
            let size = at.to_vec2().max(Vec2::from(SIZE)).round();
            ui.ctx().send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
    }

    fn caption(&mut self, ui: &mut Ui, bar: Rect) {
        let (active, large) = ui.input(|i| (i.viewport().focused.unwrap_or(true), i.viewport().maximized.unwrap_or(false)));
        let (from, to) = if active { (NAVY, Color32::from_rgb(166, 202, 240)) } else { (SHADOW, Color32::from_rgb(192, 192, 192)) };
        let mut mesh = Mesh::default();
        for (at, color) in [(bar.left_top(), from), (bar.right_top(), to), (bar.right_bottom(), to), (bar.left_bottom(), from)] {
            mesh.colored_vertex(at, color);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(Shape::mesh(mesh));
        stamp(ui.painter(), bar.min + vec2(2.0, 1.0), &PICTURE, paint);
        self.face.write(ui.painter(), bar.min + vec2(21.0, 2.0), TITLE, if active { WHITE } else { FACE }, true);
        let response = ui.interact(bar.with_max_x(bar.right() - 54.0), Id::unique("caption"), Sense::click_and_drag());
        if response.double_clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!large));
        } else if response.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let grow: &[&str] = if large { &RESTORE } else { &GROW };
        let buttons: [(&str, f32, &[&str], Vec2); 3] =
            [("Minimize", 52.0, &SHRINK, vec2(4.0, 9.0)), ("Maximize", 36.0, grow, vec2(3.0, 2.0)), ("Close", 18.0, &CLOSE, vec2(4.0, 3.0))];
        for (name, left, picture, inset) in buttons {
            let area = Rect::from_min_size(pos2(bar.right() - left, bar.top() + 2.0), vec2(16.0, 14.0));
            let response = ui.interact(area, Id::unique(name), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            let down = response.is_pointer_button_down_on() && response.hovered();
            raised(ui.painter(), area);
            if down {
                frame(ui.painter(), area, DARK, WHITE);
                frame(ui.painter(), area.shrink(1.0), SHADOW, FACE);
            }
            stamp(ui.painter(), area.min + inset + if down { vec2(1.0, 1.0) } else { Vec2::ZERO }, picture, solid(BLACK));
            if response.clicked() {
                ui.ctx().send_viewport_cmd(match name {
                    "Minimize" => ViewportCommand::Minimized(true),
                    "Maximize" => ViewportCommand::Maximized(!large),
                    _ => ViewportCommand::Close,
                });
            }
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        let native = ui.ctx().native_pixels_per_point().unwrap_or(1.0);
        let whole = native.round().max(1.0) / native;
        if (ui.ctx().zoom_factor() - whole).abs() > 0.001 {
            ui.ctx().set_zoom_factor(whole);
        }
        self.refresh();
        let all = ui.ctx().content_rect();
        ui.set_clip_rect(all);
        block(ui.painter(), all, FACE);
        frame(ui.painter(), all, FACE, DARK);
        frame(ui.painter(), all.shrink(1.0), WHITE, SHADOW);
        let inner = all.shrink(BORDER);
        self.caption(ui, inner.with_max_y(inner.top() + CAPTION));
        let client = inner.with_min_y(inner.top() + CAPTION + 1.0);
        let running = self.engine.is_some();
        let face = self.face.clone();
        let tabs = Rect::from_min_max(client.min + vec2(GAP, GAP), pos2(client.right() - GAP * 2.0 - BUTTON.x, client.top() + GAP + TAB_HEIGHT));
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(tabs));
        let mut board = Board { ui: &mut page, face: &face, origin: tabs.min + vec2(0.0, 20.0), enabled: true };
        board.tabs(tabs, &TABS, &mut self.tab);
        board.enabled = !running;
        match self.tab {
            0 => self.start_page(&mut board),
            1 => self.loot_page(&mut board),
            2 => self.nether_page(&mut board),
            _ => self.effort_page(&mut board),
        }
        let mut board = Board { ui, face: &face, origin: pos2(tabs.right() + GAP, tabs.top() + 20.0), enabled: true };
        let ready = !running && self.filter.problem().is_none();
        let place = |board: &Board, y: f32| board.area(0.0, y, BUTTON.x, BUTTON.y);
        board.enabled = ready;
        let enter = board.ui.input(|i| i.key_pressed(Key::Enter)) && board.ui.memory(|m| m.focused().is_none());
        if board.button(place(&board, 0.0), "Find Now", true) || ready && enter {
            self.begin();
        }
        board.enabled = running;
        if board.button(place(&board, 28.0), "Stop", false) {
            self.halt();
        }
        board.enabled = !running;
        if board.button(place(&board, 56.0), "New Search", false) {
            self.reset();
        }
        board.enabled = self.chosen.is_some();
        let shortcut = board.ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy)));
        if board.button(place(&board, 92.0), "Copy Seed", false) || shortcut {
            self.copy();
        }
        board.enabled = !self.hits.is_empty();
        if board.button(place(&board, 120.0), "Save List", false) {
            self.save();
        }
        board.enabled = true;
        let status = Rect::from_min_max(pos2(client.left(), client.bottom() - 19.0), client.max);
        let list = Rect::from_min_max(pos2(client.left() + GAP, tabs.bottom() + GAP), pos2(client.right() - GAP, status.top() - GAP + 3.0));
        self.results(&mut board, list);
        self.status(&board, status);
        self.grip(ui, status);
        if self.engine.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        } else if self.note.is_some() {
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
    }
}

fn details(hit: &Hit) -> Vec<String> {
    let mut lines = vec![format!("Spawn: {}, {}", hit.spawn.0, hit.spawn.1), format!("{}: {}, {}", NAMES[hit.start as usize], hit.start_at.0, hit.start_at.1)];
    lines.extend(hit.bastion.map(|b| format!("{} bastion: {}, {} (Nether)", KINDS[b.0 as usize], b.1, b.2)));
    lines.extend(hit.fortress.map(|f| format!("Fortress: {}, {} (Nether)", f.0, f.1)));
    if !hit.chest.is_empty() {
        lines.push(String::new());
        lines.extend(hit.chest.iter().cloned());
    }
    lines
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        FACE.to_normalized_gamma_f32()
    }
}
