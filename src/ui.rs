use crate::classic::{Classic, icon};
use crate::engine::{Effort, Engine};
use crate::estimate::{History, Key as EstimateKey, Predictor, Sample};
use crate::filter::{FARTHEST, Filter, Hit, LootOdds, Rule, Start};
use crate::look::Look;
use crate::loot::{BOOK, Choice};
use crate::midnight::Midnight;
use crate::skin::{Cell, Feel, LINE, Lamp, Part, Scene, Skin, Tag, Tagged};
use crate::updates::{self, Setting, Updates};
use crate::widgets::Board;
use eframe::egui::{self, CursorIcon, Id, Key, Rect, Sense, Ui, Vec2, ViewportCommand, pos2, vec2};
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

const NAME: &str = "Sift";
const ABOUT: &str = "Seed Finder for 1.16.1";
const BUTTONS: [f32; 5] = [0.0, 28.0, 56.0, 92.0, 120.0];
const TABS: [&str; 5] = ["Start", "Chest Loot", "Nether", "Performance", "Look"];
const LOOK_TAB: usize = 4;
const COLUMNS: [&str; 6] = ["Seed", "Start", "Distance", "Bastion", "Fortress", "Chest Loot"];
const PLACES: [&str; 5] = ["Village blacksmith", "Ruined portal", "Shipwreck", "Desert temple", "Buried treasure"];
const NAMES: [&str; 5] = ["Village", "Ruined portal", "Shipwreck", "Desert temple", "Buried treasure"];
const SHORT: [&str; 5] = ["Village", "Portal", "Shipwreck", "Temple", "Treasure"];
const PLURALS: [&str; 5] = ["blacksmiths", "ruined portals", "shipwrecks", "desert temples", "buried treasures"];
const KINDS: [&str; 4] = ["Housing", "Stables", "Treasure", "Bridge"];
const PATIENCE: Duration = Duration::from_millis(150);

fn dress(look: Look, context: &egui::Context) -> Rc<dyn Skin> {
    match look {
        Look::Classic => Rc::new(Classic::new(context)),
        Look::Midnight => Rc::new(Midnight::new(context)),
    }
}

pub fn open() -> eframe::Result {
    let look = Look::load();
    let size = match look {
        Look::Classic => crate::classic::SIZE,
        Look::Midnight => crate::midnight::SIZE * crate::midnight::ZOOM,
    };
    let viewport = egui::ViewportBuilder::default().with_inner_size(size).with_min_inner_size(size).with_title(format!("{NAME} - {ABOUT}")).with_decorations(false).with_transparent(true).with_icon(icon());
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("sift", options, Box::new(move |context| Ok(Box::new(App::new(&context.egui_ctx, look)))))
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
    look: Look,
    next: Option<Look>,
    skins: [Option<Rc<dyn Skin>>; 2],
    refit: Option<Vec2>,
    size: Vec2,
    nether: [(bool, i32); 2],
    choices: [Vec<Choice>; 5],
    pick: Pick,
    marked: Option<usize>,
    rarity: [Option<LootOdds>; 5],
    history: History,
    predictor: Predictor,
    updates: Updates,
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
    pub fn new(context: &egui::Context, look: Look) -> Self {
        let choices = Start::ALL.map(|start| BOOK.choices(start));
        let start = Start::Portal as usize;
        let sword = choices[start].iter().position(|c| BOOK.items[c.item as usize] == "golden_sword").unwrap_or(0);
        App {
            filter: Filter::default(),
            effort: Effort::Medium,
            tab: 0,
            look,
            next: Some(look),
            skins: Look::ALL.map(|each| (each == look).then(|| dress(look, context))),
            refit: Some(Vec2::ZERO),
            size: Vec2::ZERO,
            nether: [(true, Filter::default().bastion_distance), (true, Filter::default().fortress_distance)],
            choices,
            pick: Pick { start, item: sword, enchant: 0, level: 1, count: 1 },
            marked: None,
            rarity: [None; 5],
            history: history_path().as_deref().map(History::load).unwrap_or_default(),
            predictor: Predictor::default(),
            updates: Updates::start(),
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
        self.predictor.cancel();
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
            let elapsed = engine.began.elapsed();
            engine.stop();
            self.hits = engine.shared.best();
            self.arrange();
            let tally = engine.shared.tally();
            self.before = (self.before.0 + tally.found, self.before.1 + elapsed);
            let key = EstimateKey::new(&engine.shared.filter, self.effort);
            let sample = Sample::new(elapsed, tally.matches);
            if let Some(path) = history_path() {
                if let Err(problem) = self.history.record_at(&path, key.clone(), sample) {
                    self.history.record(key, sample);
                    self.say(format!("Could not save rate history: {problem}"));
                }
            } else {
                self.history.record(key, sample);
            }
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
        let left = 10.0 + board.skin.metrics().indent;
        for (start, x, y) in [(0, 0.0, 26.0), (1, 0.0, 46.0), (2, 0.0, 66.0), (3, 110.0, 26.0), (4, 110.0, 46.0)] {
            board.check(left + x, y, NAMES[start], Some(Tag::Start(start)), &mut filter.starts[start]);
        }
        board.label(268.0, 18.0, "Within");
        board.spin("Blocks of spawn", board.area(308.0, 14.0, 54.0, 21.0), &mut filter.start_distance, 16, 256, 8);
        board.label(368.0, 18.0, "blocks of spawn");
        board.label(268.0, 46.0, "At least");
        board.spin("Iron in the chests", board.area(308.0, 42.0, 54.0, 21.0), &mut filter.iron, 0, 30, 1);
        board.label(368.0, 46.0, "iron in the chests");
        board.check(268.0, 72.0, "Village has a blacksmith", None, &mut filter.smith);
        board.check(268.0, 92.0, "Portal can be finished and lit", None, &mut filter.portal_ready);
        board.hint(12.0, 112.0, "Iron does not apply to ruined portals. For anything else, use the Chest Loot tab.");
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
        if board.button(board.area(260.0, 35.0, 62.0, 23.0), "Add >", Part::Other) {
            self.add_rule();
        }
        board.enabled = all_on && self.marked.is_some_and(|m| m < self.filter.rules.len());
        if board.button(board.area(260.0, 62.0, 62.0, 23.0), "< Remove", Part::Other) {
            let gone = self.filter.rules.remove(self.marked.take().unwrap_or(0));
            self.rarity[gone.start as usize] = None;
        }
        board.enabled = all_on;
        board.label(332.0, 10.0, "Chests must contain:");
        let lines: Vec<(String, Tag, bool)> =
            self.filter.rules.iter().map(|r| (format!("{}: {}", SHORT[r.start as usize], r.label()), Tag::Start(r.start as usize), self.filter.starts[r.start as usize])).collect();
        let right = board.ui.max_rect().right();
        let list = Rect::from_min_max(board.origin + vec2(332.0, 26.0), pos2(right - 10.0 - board.skin.metrics().inset.x, board.origin.y + 106.0));
        board.list("Rules", list, &lines, &mut self.marked, &mut self.tops[0]);
        let start = Start::ALL[self.pick.start];
        if self.filter.rules_for(start).next().is_some() {
            let odds = *self.rarity[self.pick.start].get_or_insert_with(|| self.filter.loot_odds(start, PATIENCE));
            let (lead, count) = match odds {
                LootOdds::About(count) => ("About", count),
                LootOdds::RarerThan(count) => ("Fewer than", count),
            };
            let words = format!("{lead} 1 in {} {} match.", grouped(rounded(count)), PLURALS[self.pick.start]);
            board.hint(10.0, 115.0, &words);
        } else {
            board.hint(10.0, 115.0, "Everything in the list has to be in the chests of that start.");
        }
        board.enabled = true;
        self.estimate(board);
        board.enabled = all_on;
    }

    fn estimate(&mut self, board: &Board) {
        if let Some(problem) = self.filter.problem() {
            self.predictor.cancel();
            board.hint(10.0, 133.0, problem);
            return;
        }
        let key = EstimateKey::new(&self.filter, self.effort);
        let live = self.engine.as_ref().map(|e| Sample::new(e.began.elapsed(), e.shared.tally().matches));
        if let Some(estimate) = self.predictor.get(&key, &self.history, live, board.ui.ctx()) {
            let (rates, eta) = estimate.lines();
            board.hint(10.0, 133.0, &format!("Matching seeds: {rates}"));
            board.hint(10.0, 151.0, &format!("{eta} ({})", estimate.source));
        } else {
            let words = if self.predictor.sampling() {
                "Estimating matching seeds for these settings..."
            } else if live.is_some() {
                "Waiting for enough search data to estimate matching seeds..."
            } else {
                "Not enough data to estimate a rate. Run a search to collect more."
            };
            board.hint(10.0, 133.0, words);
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
            board.check(12.0, y, name, None, on);
            board.enabled = all_on && *on;
            board.spin(["Blocks to bastion", "Blocks to fortress"][index], board.area(118.0, y - 3.0, 54.0, 21.0), distance, 8, FARTHEST, 8);
            board.label(178.0, y + 1.0, "blocks of the portal");
            if index == 0 {
                for (kind, name) in KINDS.iter().enumerate() {
                    board.check(30.0 + kind as f32 * 84.0, 38.0, name, Some(Tag::Bastion(kind)), &mut self.filter.bastions[kind]);
                }
            }
            board.enabled = all_on;
        }
        self.filter.bastion_distance = if self.nether[0].0 { self.nether[0].1 } else { 0 };
        self.filter.fortress_distance = if self.nether[1].0 { self.nether[1].1 } else { 0 };
        board.check(12.0, 96.0, "No basalt deltas around the portal", None, &mut self.filter.no_deltas);
        board.hint(12.0, 118.0, "Measured in Nether blocks from where a portal built at the start comes out.");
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

    fn look_page(&mut self, board: &mut Board) {
        let looks = [(Look::Classic, "Classic: the plain dialog window"), (Look::Midnight, "Midnight: black glass under a square moon")];
        for (index, (look, words)) in looks.into_iter().enumerate() {
            if board.radio(12.0, 14.0 + index as f32 * 22.0, words, self.next.unwrap_or(self.look) == look) && look != self.look {
                self.next = Some(look);
                if let Err(problem) = look.save() {
                    self.say(format!("Could not remember the look: {problem}"));
                }
            }
        }
        board.hint(12.0, 66.0, "Both do the same things. You can switch in the middle of a search.");
        for (setting, words, y) in [
            (Setting::Check, "Automatically check for updates", 92.0),
            (Setting::Download, "Automatically download and install updates", 113.0),
        ] {
            if let Some(current) = self.updates.setting(setting) {
                let mut selected = current;
                board.enabled = matches!(setting, Setting::Check) || self.updates.setting(Setting::Check) == Some(true);
                board.check(12.0, y, words, None, &mut selected);
                if selected != current {
                    self.updates.set(setting, selected);
                }
            }
        }
        board.enabled = true;
        let label = if self.updates.available() { "Check for Updates" } else { "View Releases" };
        if board.button(board.area(12.0, 137.0, 118.0, 23.0), label, Part::Other) {
            if self.updates.available() {
                self.updates.check();
            } else {
                board.ui.ctx().open_url(egui::OpenUrl::new_tab(updates::RELEASES));
            }
        }
        board.hint(142.0, 142.0, &format!("Sift {}", env!("CARGO_PKG_VERSION")));
    }

    fn results(&mut self, board: &mut Board, area: Rect) {
        let painter = board.ui.painter().clone();
        let skin = board.skin;
        let metrics = skin.metrics();
        skin.sheet(&painter, area, true, true);
        let inside = area.shrink(metrics.sheet);
        let body = Rect::from_min_max(inside.min + vec2(0.0, metrics.head + metrics.sill), inside.max);
        let shown = (body.height() / metrics.row) as i32;
        let long = self.hits.len() as i32 > shown;
        let right = if long { body.right() - metrics.bar } else { body.right() };
        let mut widths = [0.0; 6];
        widths[..5].copy_from_slice(&metrics.columns);
        widths[5] = right - inside.left() - widths.iter().sum::<f32>();
        let mut x = inside.left();
        for (index, name) in COLUMNS.iter().enumerate() {
            let head = Rect::from_min_size(pos2(x, inside.top()), vec2(widths[index], metrics.head));
            let response = board.touch(name, head, Sense::click());
            skin.head(&painter, head, name, (self.order.0 == index).then_some(self.order.1), board.feel(&response));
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
            skin.corner(&painter, Rect::from_min_max(pos2(right, inside.top()), pos2(inside.right(), body.top())));
            board.scrollbar("Results", Rect::from_min_max(pos2(right, body.top()), body.max), &mut self.tops[1], self.hits.len() as i32, shown);
        }
        board.wheel("Results", body, metrics.row, &mut self.tops[1]);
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
        for row in 0..shown.max(0) as usize {
            let Some(hit) = self.hits.get(self.tops[1] as usize + row) else { break };
            let line = Rect::from_min_max(pos2(body.left(), body.top() + row as f32 * metrics.row), pos2(right, body.top() + (row + 1) as f32 * metrics.row));
            let response = board.touch(&format!("Result {row}"), line, Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Seed {}", hit.seed)));
            if response.clicked() || response.is_pointer_button_down_on() {
                self.chosen = Some(hit.seed);
                board.ui.memory_mut(|m| m.stop_text_input());
            }
            twice |= response.double_clicked();
            let picked = self.chosen == Some(hit.seed);
            skin.line(&painter, line, picked, response.hovered());
            let cells = [
                hit.seed.to_string(),
                NAMES[hit.start as usize].to_string(),
                hit.start_distance.to_string(),
                hit.bastion.map_or("-".into(), |b| format!("{} {}", KINDS[b.0 as usize], b.3)),
                hit.fortress.map_or("-".into(), |f| f.2.to_string()),
                hit.loot.clone(),
            ];
            let tags = [None, Some(Tag::Start(hit.start as usize)), None, hit.bastion.map(|b| Tag::Bastion(b.0 as usize)), None, None];
            let mut x = line.left();
            let top = line.top() + ((metrics.row - LINE) / 2.0).floor();
            for (column, (words, width)) in cells.iter().zip(widths).enumerate() {
                skin.cell(&painter, pos2(x + 6.0, top), Cell { column, words, tag: tags[column], room: width - 10.0, picked });
                x += width;
            }
            if response.hovered() && !response.is_pointer_button_down_on() {
                let still = board.ui.input(|i| i.pointer.time_since_last_movement());
                if still > 0.5 {
                    let at = board.ui.input(|i| i.pointer.latest_pos()).unwrap_or(line.min);
                    board.tip(Id::unique("details"), &details(hit), at, board.ui.ctx().content_rect().shrink(metrics.edge));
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
        let panes = [rate, if ran { format!("{} matched", grouped(found)) } else { String::new() }, if ran { clock(time) } else { String::new() }];
        let mut right = area.right();
        for (index, words) in panes.iter().enumerate().rev() {
            let pane = Rect::from_min_max(pos2(right - board.skin.metrics().panes[index], area.top()), pos2(right, area.bottom()));
            board.pane(pane, index + 1, words);
            right = pane.left() - 2.0;
        }
        board.pane(Rect::from_min_max(area.min, pos2(right, area.bottom())), 0, &main);
    }

    fn grip(&self, ui: &Ui, skin: &dyn Skin, area: Rect) {
        skin.grip(ui.painter(), area);
        let reach = Vec2::splat(skin.metrics().edge);
        let response = ui.interact(Rect::from_min_max(area.max - vec2(14.0, 14.0), area.max + reach), Id::unique("grip"), Sense::drag());
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeNwSe);
        }
        if let Some(at) = response.interact_pointer_pos().filter(|_| response.dragged()) {
            let size = at.to_vec2().max(skin.metrics().size).round();
            ui.ctx().send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
    }

    fn caption(&self, ui: &Ui, skin: &dyn Skin, bar: Rect, scene: Scene) {
        skin.caption(ui.painter(), bar, NAME, ABOUT, scene.active);
        let lamps = [("Minimize", Lamp::Minimize), ("Maximize", if scene.large { Lamp::Restore } else { Lamp::Maximize }), ("Close", Lamp::Close)];
        let handle = bar.with_max_x(skin.lamp_area(bar, 0).left() - 2.0);
        let response = ui.interact(handle, Id::unique("caption"), Sense::click_and_drag());
        if response.double_clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!scene.large));
        } else if response.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        for (index, (name, lamp)) in lamps.into_iter().enumerate() {
            let area = skin.lamp_area(bar, index);
            let response = ui.interact(area, Id::unique(name), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            let over = response.hovered();
            skin.lamp(ui.painter(), area, lamp, Feel { on: true, down: response.is_pointer_button_down_on() && over, over, focus: response.has_focus() });
            if response.clicked() {
                ui.ctx().send_viewport_cmd(match lamp {
                    Lamp::Minimize => ViewportCommand::Minimized(true),
                    Lamp::Close => ViewportCommand::Close,
                    _ => ViewportCommand::Maximized(!scene.large),
                });
            }
        }
    }

    fn change(&mut self, context: &egui::Context) -> Rc<dyn Skin> {
        let native = context.native_pixels_per_point().unwrap_or(1.0);
        if let Some(next) = self.next {
            let ready = self.skins[next as usize].is_some();
            let skin = self.skins[next as usize].get_or_insert_with(|| dress(next, context)).clone();
            let zoom = skin.zoom(native);
            if ready && (context.zoom_factor() - zoom).abs() < 0.001 {
                self.look = next;
                self.next = None;
                context.set_theme(skin.metrics().theme);
            } else {
                context.set_zoom_factor(zoom);
                context.request_repaint();
            }
        }
        let skin = self.skins[self.look as usize].get_or_insert_with(|| dress(self.look, context)).clone();
        if self.next.is_none() {
            let zoom = skin.zoom(native);
            if (context.zoom_factor() - zoom).abs() > 0.001 {
                context.set_zoom_factor(zoom);
            }
        }
        skin
    }

    fn fit(&mut self, context: &egui::Context, skin: &dyn Skin, large: bool) {
        let (now, least) = (context.content_rect().size(), skin.metrics().size);
        let Some(spare) = self.refit.take() else { return };
        context.send_viewport_cmd(ViewportCommand::MinInnerSize(least));
        if !large && now != least + spare {
            context.send_viewport_cmd(ViewportCommand::InnerSize(least + spare));
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        let before = (self.look, ui.ctx().content_rect().size());
        let skin = self.change(ui.ctx());
        let skin = skin.as_ref();
        let metrics = skin.metrics();
        self.refresh();
        let all = ui.ctx().content_rect();
        ui.set_clip_rect(all);
        let running = self.engine.is_some();
        let (active, large) = ui.input(|i| (i.viewport().focused.unwrap_or(true), i.viewport().maximized.unwrap_or(false)));
        let searched = self.before.1 + self.engine.as_ref().map_or(Duration::ZERO, |e| e.began.elapsed());
        let scene = Scene { searched, live: running, active, large };
        skin.window(ui.painter(), all, scene);
        let inner = all.shrink(metrics.edge);
        self.caption(ui, skin, inner.with_max_y(inner.top() + metrics.caption), scene);
        let client = inner.with_min_y(inner.top() + metrics.caption + 1.0);
        let gap = metrics.gap;
        let tabs = Rect::from_min_max(client.min + vec2(gap, gap), pos2(client.right() - gap * 2.0 - metrics.button.x, client.top() + gap + metrics.strip + metrics.page));
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(tabs));
        let mut board = Board { ui: &mut page, skin, origin: tabs.min + vec2(0.0, metrics.strip) + metrics.inset, enabled: true };
        board.tabs(tabs, &TABS, &mut self.tab);
        if self.tab != 1 { self.predictor.cancel(); }
        board.enabled = !running || self.tab == LOOK_TAB;
        match self.tab {
            0 => self.start_page(&mut board),
            1 => self.loot_page(&mut board),
            2 => self.nether_page(&mut board),
            LOOK_TAB => self.look_page(&mut board),
            _ => self.effort_page(&mut board),
        }
        let mut board = Board { ui, skin, origin: pos2(tabs.right() + gap, tabs.top() + metrics.strip), enabled: true };
        let ready = !running && self.filter.problem().is_none();
        let stretch = (metrics.page - 143.0) / 4.0;
        let place = |board: &Board, index: usize| board.area(0.0, BUTTONS[index] + stretch * index as f32, metrics.button.x, metrics.button.y);
        board.enabled = ready;
        let enter = board.ui.input(|i| i.key_pressed(Key::Enter)) && board.ui.memory(|m| m.focused().is_none());
        let first = place(&board, 0);
        if board.button(first.with_min_y(first.top() - metrics.lead), "Find Now", Part::Find) || ready && enter {
            self.begin();
        }
        board.enabled = running;
        if board.button(place(&board, 1), "Stop", Part::Stop) {
            self.halt();
        }
        board.enabled = !running;
        if board.button(place(&board, 2), "New Search", Part::Other) {
            self.reset();
        }
        board.enabled = self.chosen.is_some();
        let shortcut = board.ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy)));
        if board.button(place(&board, 3), "Copy Seed", Part::Other) || shortcut {
            self.copy();
        }
        board.enabled = !self.hits.is_empty();
        if board.button(place(&board, 4), "Save List", Part::Other) {
            self.save();
        }
        board.enabled = true;
        let status = Rect::from_min_max(pos2(client.left(), client.bottom() - metrics.status), client.max);
        let list = Rect::from_min_max(pos2(client.left() + gap, tabs.bottom() + gap), pos2(client.right() - gap, status.top() - metrics.foot));
        self.results(&mut board, list);
        self.status(&board, status);
        self.grip(ui, skin, status);
        if before.0 != self.look {
            let old = self.skins[before.0 as usize].as_ref().map_or(before.1, |s| s.metrics().size);
            self.refit = Some((self.size - old).max(Vec2::ZERO));
        }
        if self.next.is_none() {
            self.fit(ui.ctx(), skin, large);
            self.size = ui.ctx().content_rect().size();
        }
        if self.engine.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        } else if self.note.is_some() {
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.predictor.cancel();
        self.halt();
    }
}

fn history_path() -> Option<std::path::PathBuf> {
    Some(crate::look::settings_dir()?.join("search-history-v1.json"))
}

fn details(hit: &Hit) -> Vec<Tagged> {
    let mut lines = vec![
        (format!("Spawn: {}, {}", hit.spawn.0, hit.spawn.1), None),
        (format!("{}: {}, {}", NAMES[hit.start as usize], hit.start_at.0, hit.start_at.1), Some(Tag::Start(hit.start as usize))),
    ];
    lines.extend(hit.bastion.map(|b| (format!("{} bastion: {}, {} (Nether)", KINDS[b.0 as usize], b.1, b.2), Some(Tag::Bastion(b.0 as usize)))));
    lines.extend(hit.fortress.map(|f| (format!("Fortress: {}, {} (Nether)", f.0, f.1), None)));
    if !hit.chest.is_empty() {
        lines.push(Default::default());
        lines.extend(hit.chest.iter().map(|words| (words.clone(), None)));
    }
    lines
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.predictor.cancel();
        self.halt();
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        self.skins[self.look as usize].as_ref().map_or([0.0; 4], |skin| skin.clear())
    }
}
