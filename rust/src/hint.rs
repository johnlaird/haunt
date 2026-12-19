//! The gammax guide: the next correct move, from a verified solution.
//!
//! The solution (src/solution.rs) is a list of steps, each with the PLACE
//! the player should be in before taking it.  The guide keeps a pointer
//! into it.  Asked for a hint, it finds the first remaining step for the
//! player's current place; if the player has wandered off the route it
//! gives the first move of the shortest way back (from the map of moves in
//! EDGES).  Gate questions are answered from the question just asked, and
//! "wait" steps repeat until the bus or truck shows up.  None of this is in
//! the game's rules: the guide only reads the game's output and PLACE.

use crate::solution::{EDGES, SOLUTION};
use std::collections::{HashMap, VecDeque};

/// The gate attendant's questions and the answers the rules accept.
const ANSWERS: &[(&str, &str)] = &[
    ("what is your quest", "treasure"),
    ("which sex", "none"),
    ("favorite color", "blue"),
    ("largest number of living alumni", "michigan"),
    ("bristle dartboard", "16"),
    ("owned the Titanic", "white star"),
    ("more than 1500 productions", "haunt"),
    ("rob Superman", "gold kryptonite"),
    ("first test-tube baby", "louise joy brown"),
    ("capital of Assyria", "nineveh"),
    ("unladen swallow", "95"),
];

pub struct Guide {
    /// first step not yet done
    next: usize,
    /// the step the player's last command carried out, settled once the reply is in
    pending: Option<usize>,
    /// game output since the player's last command (and a little before)
    recent: String,
}

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

impl Default for Guide {
    fn default() -> Self {
        Guide::new()
    }
}

impl Guide {
    pub fn new() -> Guide {
        Guide { next: 0, pending: None, recent: String::new() }
    }

    /// Feed the game's output as it arrives.
    pub fn output(&mut self, s: &str) {
        self.recent.push_str(s);
        if self.recent.len() > 4000 {
            let mut cut = self.recent.len() - 2000;
            while !self.recent.is_char_boundary(cut) {
                cut += 1;
            }
            self.recent.drain(..cut);
        }
    }

    /// Settle the last command now that the game has replied.
    fn settle(&mut self) {
        if let Some(i) = self.pending.take() {
            self.next = match SOLUTION[i].2 {
                Some(until) if !self.recent.contains(until) => i,
                _ => i + 1,
            };
        }
    }

    fn answer(&self) -> String {
        // the most recently asked question wins
        let low = self.recent.to_lowercase();
        ANSWERS
            .iter()
            .filter_map(|(q, a)| low.rfind(&q.to_lowercase()).map(|p| (p, *a)))
            .max_by_key(|(p, _)| *p)
            .map(|(_, a)| a.to_string())
            .unwrap_or_else(|| "haunt".into())
    }

    fn step_for(&self, place: &str) -> Option<usize> {
        (self.next..SOLUTION.len()).find(|&i| SOLUTION[i].1 == place)
    }

    fn cmd_of(&self, i: usize) -> String {
        match SOLUTION[i].0 {
            "?answer" => self.answer(),
            c => c.to_string(),
        }
    }

    /// Shortest way from `from` to `to` over the known moves: the first command.
    fn route(from: &str, to: &str) -> Option<&'static str> {
        let mut adj: HashMap<&str, Vec<(&'static str, &'static str)>> = HashMap::new();
        for (a, d, b) in EDGES {
            if !d.starts_with('?') {
                adj.entry(a).or_default().push((d, b));
            }
        }
        let mut first: HashMap<&str, &'static str> = HashMap::new();
        let mut q = VecDeque::new();
        q.push_back(from);
        first.insert(from, "");
        while let Some(p) = q.pop_front() {
            if p == to {
                return first.get(p).copied().filter(|c| !c.is_empty());
            }
            for (d, b) in adj.get(p).cloned().unwrap_or_default() {
                if !first.contains_key(b) {
                    let f = if p == from { d } else { first[p] };
                    first.insert(b, f);
                    q.push_back(b);
                }
            }
        }
        None
    }

    /// Make sure some remaining step can be reached from `place`; if not
    /// (thrown out at the gate, say), go back to where this place first
    /// appears in the solution and replay from there.
    fn rejoin(&mut self, place: &str) {
        if self.next >= SOLUTION.len() || self.step_for(place).is_some() {
            return;
        }
        if Self::route(place, SOLUTION[self.next].1).is_some() {
            return;
        }
        if let Some(j) = (0..self.next).find(|&j| SOLUTION[j].1 == place) {
            self.next = j;
        }
    }

    /// The next correct move for a player at `place`.
    pub fn hint(&mut self, place: &str) -> String {
        self.settle();
        self.rejoin(place);
        if self.next >= SOLUTION.len() {
            return "stop".into();
        }
        if let Some(i) = self.step_for(place) {
            return self.cmd_of(i);
        }
        match Self::route(place, SOLUTION[self.next].1) {
            Some(c) => c.to_string(),
            None => self.cmd_of(self.next),
        }
    }

    /// The player typed `cmd` at `place`; call this before the game replies.
    pub fn typed(&mut self, cmd: &str, place: &str) {
        self.settle();
        self.rejoin(place);
        self.pending = self.step_for(place).filter(|&i| SOLUTION[i].0 == "?answer" || norm(cmd) == norm(&self.cmd_of(i)));
        self.recent.clear();
    }
}
