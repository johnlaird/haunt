//! The automatic map (Haunt-map, and `haunt --map`).
//!
//! maps/automap.tsv (made offline by tools/automap.py from the 1982 rules)
//! puts every place in an area -- the grounds, a floor of the house, a level
//! of the ducts, a depth of the ocean -- and gives it a cell there.  Before
//! each command, `observe` reads working memory and what the game printed
//! since the last command, and remembers the places visited, the moves made
//! between neighbouring places, where the player left the area, and the
//! objects the game has described in each place.  `view` gives the explored
//! part of the current area, for Haunt-map to draw; `render_text` draws it
//! as text for the console.  Nothing here changes working memory, so the
//! game plays exactly as it does without the map.

use crate::engine::{Wme, WmeId};
use crate::printer::princ_string;
use crate::value::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const TABLE: &str = include_str!("../maps/automap.tsv");

struct Area {
    title: String,
    /// label width inside the brackets; 1 for the small cells of a grid
    width: usize,
    legend: String,
    marks: Vec<(i32, i32, char)>,
}

struct Cell {
    area: usize,
    x: i32,
    y: i32,
    label: String,
}

/// One explored cell of the current area.
#[derive(Clone, Debug)]
pub struct MapCell {
    pub x: i32,
    pub y: i32,
    /// the room's name, or for a grid cell a one-letter sign ("G", ":") or ""
    pub label: String,
    pub here: bool,
    /// how the player has left this place for somewhere not next to it:
    /// '^' up, 'v' down, '=' both, '+' some other way
    pub exit: Option<char>,
    /// objects the game has described here (lower case)
    pub objects: Vec<String>,
    /// in a grid, the letter that keys this cell's objects in the legend
    pub letter: Option<char>,
}

/// The explored part of the current area.
#[derive(Clone, Debug)]
pub struct MapView {
    pub title: String,
    /// what the area's own signs mean ("# the house, G garage")
    pub legend: String,
    /// small square cells (lawn, racks, ducts, ocean) rather than rooms
    pub grid: bool,
    pub width: usize,
    pub x0: i32,
    pub x1: i32,
    pub y0: i32,
    pub y1: i32,
    pub cells: Vec<MapCell>,
    /// moves made between neighbouring cells
    pub links: Vec<((i32, i32), (i32, i32))>,
    /// landmarks drawn whether visited or not: '#' the house, 'G' the garage
    pub marks: Vec<(i32, i32, char)>,
    /// directions the player could go from here now (N S E W U D), filled
    /// in by the engine
    pub open: Vec<char>,
}

impl MapView {
    pub fn cell(&self, x: i32, y: i32) -> Option<&MapCell> {
        self.cells.iter().find(|c| c.x == x && c.y == y)
    }
    pub fn mark(&self, x: i32, y: i32) -> Option<char> {
        self.marks.iter().find(|m| m.0 == x && m.1 == y).map(|m| m.2)
    }
    pub fn linked(&self, a: (i32, i32), b: (i32, i32)) -> bool {
        self.links.iter().any(|&(p, q)| (p == a && q == b) || (p == b && q == a))
    }
    pub fn has_exits(&self) -> bool {
        self.cells.iter().any(|c| c.exit.is_some())
    }
}

pub struct AutoMap {
    areas: Vec<Area>,
    cells: HashMap<String, Cell>,
    /// lines the game prints when an object is lying where you are
    sightings: HashMap<String, Vec<String>>,
    visited: HashSet<String>,
    /// moves between neighbouring cells, each pair stored in sorted order
    links: HashSet<(String, String)>,
    exits: HashMap<String, BTreeSet<char>>,
    /// objects the game has mentioned at a place and that were still there
    /// the last time the player was
    seen: HashMap<String, BTreeSet<String>>,
    place: Option<String>,
    last_went: i64,
    /// draw the map in the console at every new place
    pub console: bool,
}

/// The key for a place: its atoms as the table spells them.
fn place_key(parts: &[Value]) -> String {
    parts.iter().map(|v| princ_string(v).to_uppercase()).collect::<Vec<_>>().join(" ")
}

fn atom(v: &Value) -> Option<String> {
    v.as_sym().map(|s| s.name().to_uppercase())
}

impl Default for AutoMap {
    fn default() -> Self {
        Self::new()
    }
}

impl AutoMap {
    pub fn new() -> AutoMap {
        let mut areas = Vec::new();
        let mut ids: HashMap<String, usize> = HashMap::new();
        let mut cells = HashMap::new();
        let mut sightings: HashMap<String, Vec<String>> = HashMap::new();
        for line in TABLE.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.split('\t').collect();
            match f[0] {
                "AREA" => {
                    ids.insert(f[1].to_string(), areas.len());
                    areas.push(Area {
                        width: f[2].parse().unwrap(),
                        title: f[3].to_string(),
                        legend: f.get(4).unwrap_or(&"").to_string(),
                        marks: Vec::new(),
                    });
                }
                "SEES" => sightings.entry(f[1].to_string()).or_default().push(f[2].to_uppercase()),
                "MARK" => {
                    let a = ids[f[1]];
                    areas[a].marks.push((f[2].parse().unwrap(), f[3].parse().unwrap(), f[4].chars().next().unwrap()));
                }
                area => {
                    cells.insert(
                        f[4].to_string(),
                        Cell { area: ids[area], x: f[1].parse().unwrap(), y: f[2].parse().unwrap(), label: f[3].to_string() },
                    );
                }
            }
        }
        AutoMap {
            areas,
            cells,
            sightings,
            visited: HashSet::new(),
            links: HashSet::new(),
            exits: HashMap::new(),
            seen: HashMap::new(),
            place: None,
            last_went: 0,
            console: false,
        }
    }

    /// Called whenever the game is about to read a command.  `text` is what
    /// the game printed since the last command.  Returns true if the player
    /// is somewhere new.
    pub fn observe(&mut self, wm: &HashMap<WmeId, Wme>, text: &str) -> bool {
        let mut place: Option<(i64, String)> = None;
        let mut went: Option<(i64, String)> = None;
        let mut here_objects: Vec<(String, String)> = Vec::new();
        for w in wm.values() {
            let Some(l) = w.value.as_list() else { continue };
            if l.is_empty() {
                continue;
            }
            match atom(&l[0]).as_deref() {
                Some("PLACE") if place.as_ref().is_none_or(|p| w.time > p.0) => {
                    place = Some((w.time, place_key(&l[1..])))
                }
                Some("WENT") if l.len() == 2 && went.as_ref().is_none_or(|p| w.time > p.0) => {
                    went = Some((w.time, atom(&l[1]).unwrap_or_default()))
                }
                Some("IN") if l.len() >= 3 => {
                    if let Some(obj) = atom(&l[1]) {
                        here_objects.push((obj, place_key(&l[2..])));
                    }
                }
                _ => {}
            }
        }
        let place = place.map(|p| p.1);
        let went_now = match &went {
            Some((t, d)) if *t > self.last_went => {
                self.last_went = *t;
                Some(d.clone())
            }
            _ => None,
        };
        let moved = place != self.place;
        if moved {
            if let (Some(from), Some(to), Some(dir)) = (self.place.clone(), &place, &went_now) {
                self.record_move(&from, to, dir);
            }
        }
        self.place = place.clone();
        let Some(place) = place else { return moved };
        if !self.cells.contains_key(&place) {
            return moved;
        }
        self.visited.insert(place.clone());

        // What the player can see here: objects in this place that the game
        // has named, now or on an earlier visit.
        let upper = text.to_uppercase();
        let words: HashSet<&str> = upper
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .filter(|w| !w.is_empty())
            .collect();
        let before = self.seen.remove(&place).unwrap_or_default();
        let mut now = BTreeSet::new();
        for (obj, at) in &here_objects {
            if at == &place
                && (before.contains(obj)
                    || words.contains(obj.as_str())
                    || words.contains(format!("{}S", obj).as_str())
                    || self.sightings.get(obj).is_some_and(|ls| ls.iter().any(|l| upper.contains(l.as_str()))))
            {
                now.insert(obj.clone());
            }
        }
        if !now.is_empty() {
            self.seen.insert(place.clone(), now);
        }
        moved
    }

    /// For the console: observe, and return the map as text when the player
    /// has moved.
    pub fn before_read(&mut self, wm: &HashMap<WmeId, Wme>, text: &str) -> Option<String> {
        let moved = self.observe(wm, text);
        if self.console && moved { self.view().map(|v| render_text(&v)) } else { None }
    }

    fn record_move(&mut self, from: &str, to: &str, dir: &str) {
        let (Some(a), Some(b)) = (self.cells.get(from), self.cells.get(to)) else {
            return;
        };
        let near = a.area == b.area && (a.x - b.x).abs() + (a.y - b.y).abs() == 1;
        if near {
            let pair = if from < to { (from.to_string(), to.to_string()) } else { (to.to_string(), from.to_string()) };
            self.links.insert(pair);
        } else if !(a.area == b.area && a.x == b.x && a.y == b.y) {
            let mark = match dir {
                "U" => '^',
                "D" => 'v',
                _ => '+',
            };
            self.exits.entry(from.to_string()).or_default().insert(mark);
        }
    }

    /// The explored part of the area the player is in.
    pub fn view(&self) -> Option<MapView> {
        let here = self.place.as_ref()?;
        let here_cell = self.cells.get(here)?;
        let area_ix = here_cell.area;
        let area = &self.areas[area_ix];
        let grid = area.width == 1;

        // The visited places of this area, by cell.  Two places that share
        // a cell show the one the player is in, else the first by name.
        let mut by_cell: BTreeMap<(i32, i32), Vec<&str>> = BTreeMap::new();
        for p in &self.visited {
            let c = &self.cells[p];
            if c.area == area_ix {
                by_cell.entry((c.x, c.y)).or_default().push(p);
            }
        }
        for v in by_cell.values_mut() {
            v.sort();
        }
        let xs = by_cell.keys().map(|k| k.0).chain(area.marks.iter().map(|m| m.0));
        let ys = by_cell.keys().map(|k| k.1).chain(area.marks.iter().map(|m| m.1));
        let (x0, x1) = (xs.clone().min()?, xs.max()?);
        let (y0, y1) = (ys.clone().min()?, ys.max()?);

        let mut cells = Vec::new();
        let mut next_letter = b'a';
        // north to south, west to east, so that letters read in order
        let mut keys: Vec<(i32, i32)> = by_cell.keys().copied().collect();
        keys.sort_by_key(|&(x, y)| (-y, x));
        for (x, y) in keys {
            let ps = &by_cell[&(x, y)];
            let shown = if ps.contains(&here.as_str()) { here.as_str() } else { ps[0] };
            let objects: Vec<String> = ps
                .iter()
                .filter_map(|p| self.seen.get(*p))
                .flatten()
                .map(|o| o.to_lowercase())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let set: BTreeSet<char> = ps.iter().filter_map(|p| self.exits.get(*p)).flatten().copied().collect();
            let exit = if set.contains(&'^') && set.contains(&'v') { Some('=') } else { set.iter().next().copied() };
            let letter = if grid && !objects.is_empty() && next_letter <= b'z' {
                next_letter += 1;
                Some((next_letter - 1) as char)
            } else {
                None
            };
            cells.push(MapCell {
                x,
                y,
                label: self.cells[shown].label.clone(),
                here: here_cell.x == x && here_cell.y == y,
                exit,
                objects,
                letter,
            });
        }
        let mut links = Vec::new();
        for (a, b) in &self.links {
            let (ca, cb) = (&self.cells[a], &self.cells[b]);
            if ca.area == area_ix {
                links.push(((ca.x, ca.y), (cb.x, cb.y)));
            }
        }
        Some(MapView {
            title: area.title.clone(),
            legend: area.legend.clone(),
            grid,
            width: area.width,
            x0,
            x1,
            y0,
            y1,
            cells,
            links,
            marks: area.marks.clone(),
            open: Vec::new(),
        })
    }
}

/// The map as text, for the console.
pub fn render_text(v: &MapView) -> String {
    let cw = v.width + 2; // cell width with its brackets
    let mut out = format!("  -- {} --\n", v.title);
    for y in (v.y0..=v.y1).rev() {
        let mut row = String::from("  ");
        let mut below = String::from("  ");
        for x in v.x0..=v.x1 {
            row.push_str(&cell_text(v, x, y));
            if x < v.x1 {
                let gap = if v.linked((x, y), (x + 1, y)) {
                    '-'
                } else if v.mark(x, y) == Some('#') && v.mark(x + 1, y) == Some('#') {
                    '#'
                } else {
                    ' '
                };
                row.push(gap);
            }
            if y > v.y0 {
                let mid = if v.linked((x, y), (x, y - 1)) { '|' } else { ' ' };
                let left = (cw - 1) / 2;
                below.push_str(&" ".repeat(left));
                below.push(mid);
                below.push_str(&" ".repeat(cw - 1 - left));
                if x < v.x1 {
                    below.push(' ');
                }
            }
        }
        out.push_str(row.trim_end());
        out.push('\n');
        if y > v.y0 {
            let b = below.trim_end();
            if !b.is_empty() || !v.grid {
                out.push_str(b);
                out.push('\n');
            }
        }
    }
    let mut key = String::from(if v.grid { "  @ you" } else { "  *...* you are here" });
    if v.has_exits() {
        key.push_str(", ^ up, v down, = both, + elsewhere");
    }
    if !v.legend.is_empty() {
        key.push_str(", ");
        key.push_str(&v.legend);
    }
    out.push_str(&key);
    out.push('\n');
    if !v.open.is_empty() {
        let names: Vec<&str> = v
            .open
            .iter()
            .map(|d| match d { 'N' => "north", 'S' => "south", 'E' => "east", 'W' => "west", 'U' => "up", _ => "down" })
            .collect();
        out.push_str(&format!("  You can go {}.\n", names.join(", ")));
    }
    for c in &v.cells {
        if c.objects.is_empty() {
            continue;
        }
        let list = c.objects.join(", ");
        match (v.grid, c.letter) {
            (true, Some(l)) => out.push_str(&format!("  {} {}\n", l, list)),
            (true, None) => {}
            (false, _) => out.push_str(&format!("  {}: {}\n", c.label, list)),
        }
    }
    out
}

fn cell_text(v: &MapView, x: i32, y: i32) -> String {
    let Some(c) = v.cell(x, y) else {
        return match v.mark(x, y) {
            Some('#') => "#".repeat(v.width + 2),
            Some(m) => format!(" {:^w$} ", m, w = v.width),
            None => " ".repeat(v.width + 2),
        };
    };
    if v.grid {
        let ch = if c.here {
            '@'
        } else if let Some(l) = c.letter {
            l
        } else if let Some(l) = c.label.chars().next() {
            l
        } else {
            c.exit.unwrap_or(' ')
        };
        return format!("[{}]", ch);
    }
    let inner = format!("{:<w$}{}", c.label, c.exit.unwrap_or(' '), w = v.width - 1);
    if c.here { format!("*{}*", inner) } else { format!("[{}]", inner) }
}
