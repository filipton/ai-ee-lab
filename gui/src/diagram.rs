//! Layout of the bench drawing: instruments as cards in rows by what they are wired to (signal
//! flowing left to right). Switches and adapters wired to an instrument are shown inside its card
//! next to the port they serve; the rest sit in a row of chips below. USB is a badge on the card
//! instead of a wire to the computer.

use crate::bench::{Bench, Component};
use std::collections::{HashMap, HashSet};

pub const CARD_W: f32 = 340.;
pub const CHIP_W: f32 = 190.;
pub const CHIP_H: f32 = 50.;
pub const HEAD_H: f32 = 124.;
pub const PIN_H: f32 = 28.;
const FOOT: f32 = 12.;
const GAP_X: f32 = 120.;
const GAP_Y: f32 = 64.;
const MARGIN: f32 = 40.;

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone)]
pub struct Placed {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub chip: bool,
    /// Drawn pins: (port, side), top to bottom.
    pub pins: Vec<(String, Side)>,
}

#[derive(Clone)]
pub struct WireLine {
    pub a: (f32, f32),
    pub b: (f32, f32),
    /// Which way each end leaves its card: -1 to the left, 1 to the right.
    pub da: f32,
    pub db: f32,
    pub kind: String,
    pub temporary: bool,
}

pub struct Layout {
    pub boxes: Vec<Placed>,
    pub wires: Vec<WireLine>,
    pub width: f32,
    pub height: f32,
}

fn drawn_ports(c: &Component) -> Vec<(String, Side)> {
    let mut left = vec![];
    let mut right = vec![];
    for p in &c.ports {
        if p.kind.as_deref() == Some("usb") {
            continue;
        }
        if p.dir.as_deref() == Some("out") {
            right.push((p.port.clone(), Side::Right));
        } else {
            left.push((p.port.clone(), Side::Left));
        }
    }
    left.into_iter().chain(right).collect()
}

fn rows_needed(pins: &[(String, Side)]) -> usize {
    let l = pins.iter().filter(|p| p.1 == Side::Left).count();
    let r = pins.len() - l;
    l.max(r).max(1)
}

pub fn pin_point(b: &Placed, port: &str) -> Option<(f32, f32)> {
    if b.chip {
        return Some((b.x + b.w, b.y + b.h / 2.));
    }
    let (_, side) = b.pins.iter().find(|p| p.0 == port)?;
    let index = b.pins.iter().filter(|p| p.1 == *side).position(|p| p.0 == port)?;
    let y = b.y + HEAD_H + PIN_H * index as f32 + PIN_H / 2.;
    Some((if *side == Side::Left { b.x } else { b.x + b.w }, y))
}

pub fn layout(bench: &Bench) -> Layout {
    let instruments: Vec<&Component> = bench.components.iter().filter(|c| c.is_instrument()).collect();
    let is_inst: HashSet<&str> = instruments.iter().map(|c| c.name.as_str()).collect();
    // directed edges between instruments: from the side with an "out" port
    let mut edges: Vec<(String, String)> = vec![];
    for w in &bench.wires {
        let (a, b) = (Bench::owner(&w.from), Bench::owner(&w.to));
        if a == b || !is_inst.contains(a) || !is_inst.contains(b) {
            continue;
        }
        let out_of = |r: &str| {
            bench
                .component(Bench::owner(r))
                .and_then(|c| c.ports.iter().find(|p| p.port == Bench::port_of(r)))
                .and_then(|p| p.dir.clone())
                == Some("out".into())
        };
        if out_of(&w.to) && !out_of(&w.from) {
            edges.push((b.into(), a.into()));
        } else {
            edges.push((a.into(), b.into()));
        }
    }
    // rows: connected groups; columns: longest path from a source
    let mut group: HashMap<String, usize> = HashMap::new();
    for c in &instruments {
        if group.contains_key(&c.name) {
            continue;
        }
        let g = group.values().max().map(|m| m + 1).unwrap_or(0);
        let mut todo = vec![c.name.clone()];
        while let Some(n) = todo.pop() {
            if group.insert(n.clone(), g).is_some() {
                continue;
            }
            for (a, b) in &edges {
                if *a == n && !group.contains_key(b) {
                    todo.push(b.clone());
                }
                if *b == n && !group.contains_key(a) {
                    todo.push(a.clone());
                }
            }
        }
    }
    let mut col: HashMap<String, usize> = instruments.iter().map(|c| (c.name.clone(), 0)).collect();
    for _ in 0..instruments.len() {
        for (a, b) in &edges {
            let next = col[a] + 1;
            if col[b] < next {
                col.insert(b.clone(), next);
            }
        }
    }
    // groups of one unwired instrument share a row
    let solo: HashSet<usize> = (0..=group.values().max().copied().unwrap_or(0))
        .filter(|g| group.values().filter(|x| *x == g).count() == 1 && !edges.iter().any(|(a, b)| group[a] == *g || group[b] == *g))
        .collect();
    let mut row_of: HashMap<usize, usize> = HashMap::new();
    let mut rows = 0;
    let mut solo_row = None;
    let mut groups: Vec<usize> = group.values().copied().collect::<HashSet<_>>().into_iter().collect();
    groups.sort();
    for g in groups {
        if solo.contains(&g) {
            let r = *solo_row.get_or_insert_with(|| {
                rows += 1;
                rows - 1
            });
            row_of.insert(g, r);
        } else {
            row_of.insert(g, rows);
            rows += 1;
        }
    }
    let mut solo_index: HashMap<String, usize> = HashMap::new();
    let mut k = 0;
    for c in &instruments {
        if solo.contains(&group[&c.name]) {
            solo_index.insert(c.name.clone(), k);
            k += 1;
        }
    }
    let mut boxes: Vec<Placed> = vec![];
    let mut row_y = MARGIN;
    for r in 0..rows {
        let members: Vec<&&Component> = instruments.iter().filter(|c| row_of[&group[&c.name]] == r).collect();
        let mut tallest: f32 = 0.0;
        for c in &members {
            let pins = drawn_ports(c);
            let h = HEAD_H + PIN_H * rows_needed(&pins) as f32 + FOOT;
            let column = solo_index.get(&c.name).copied().unwrap_or(col[&c.name]);
            boxes.push(Placed {
                name: c.name.clone(),
                x: MARGIN + column as f32 * (CARD_W + GAP_X),
                y: row_y,
                w: CARD_W,
                h,
                chip: false,
                pins,
            });
            tallest = tallest.max(h);
        }
        row_y += tallest + GAP_Y;
    }
    // switches and adapters wired to no instrument
    let attached: HashSet<String> = instruments.iter().flat_map(|c| bench.attached(&c.name)).map(|(_, n)| n).collect();
    let loose = bench.components.iter().filter(|c| !c.is_instrument() && !attached.contains(&c.name));
    for (i, c) in loose.enumerate() {
        boxes.push(Placed {
            name: c.name.clone(),
            x: MARGIN + i as f32 * (CHIP_W + 24.),
            y: row_y,
            w: CHIP_W,
            h: CHIP_H,
            chip: true,
            pins: vec![],
        });
    }
    let mut wires = vec![];
    for w in &bench.wires {
        let find = |r: &str| {
            let b = boxes.iter().find(|b| b.name == Bench::owner(r))?;
            let p = pin_point(b, Bench::port_of(r))?;
            Some((p, if p.0 <= b.x { -1. } else { 1. }))
        };
        if let (Some((a, da)), Some((b, db))) = (find(&w.from), find(&w.to)) {
            let kind = bench
                .component(Bench::owner(&w.from))
                .and_then(|c| c.ports.iter().find(|p| p.port == Bench::port_of(&w.from)))
                .and_then(|p| p.kind.clone())
                .unwrap_or_default();
            wires.push(WireLine { a, b, da, db, kind, temporary: w.temporary });
        }
    }
    let width = boxes.iter().map(|b| b.x + b.w).fold(0.0, f32::max) + MARGIN;
    let height = boxes.iter().map(|b| b.y + b.h).fold(0.0, f32::max) + MARGIN;
    Layout { boxes, wires, width, height }
}
