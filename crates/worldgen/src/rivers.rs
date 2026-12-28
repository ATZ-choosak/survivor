//! Rivers: where the water of the island runs down to the sea, and the beds it cuts.
//!
//! They follow the drainage of the finished terrain on a coarse grid, so every river lies in a
//! valley and none runs uphill. Where the ground falls away, the river falls with it and has cut
//! a gorge below the drop.

use std::{cmp::Reverse, collections::BinaryHeap};

use crate::config::{SEA_LEVEL, WorldConfig};

/// Distance between two points of a course, in metres.
const STEP: f32 = 2.0;
/// Rivers end where the ground lies this far below the sea, which is where low tide still is.
const MOUTH: f32 = -1.9;
/// The surface lies this far below the ground on both sides.
const FREEBOARD: f32 = 0.45;
/// A drop of this much within [`FALL_RUN`] points becomes a waterfall.
const FALL_DROP: f32 = 3.6;
const FALL_RUN: usize = 7;
/// The highest fall. A steeper mountain has several of them.
const FALL_MAX: f32 = 15.0;
/// How far from the edge of the water the ground can be cut.
const CUT: f32 = 30.0;
/// Rise of the banks next to the water, and further up.
const BANK: f32 = 0.55;
const BANK_WIDTH: f32 = 6.0;
const GORGE: f32 = 1.7;

/// A place on a river, from the spring to the mouth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RiverPoint {
    /// World `(x, z)`.
    pub at: [f32; 2],
    /// World height of the surface.
    pub level: f32,
    pub half_width: f32,
    /// Whether the water falls from here to the next point.
    pub falls: bool,
}

/// One river, or a stream that ends in one.
#[derive(Debug, Clone, PartialEq)]
pub struct River {
    pub points: Vec<RiverPoint>,
}

/// The courses, and the height of the water over every sample; negative infinity on dry land.
pub(crate) struct Carved {
    pub rivers: Vec<River>,
    pub water: Vec<f32>,
}

/// Cuts the rivers into `heights`.
pub(crate) fn carve(config: &WorldConfig, heights: &mut [f32]) -> Carved {
    let mut rivers = Vec::new();
    for course in Drainage::new(config, heights).courses(usize::from(config.rivers)) {
        let river = flow(config, heights, &course, &rivers);
        if river.points.len() > 40 {
            rivers.push(river);
        }
    }
    let side = config.samples_per_side();
    let mut water = vec![f32::NEG_INFINITY; heights.len()];
    if !rivers.is_empty() {
        // Distance to the nearest water edge so far. Closest wins, so that a gorge below a fall
        // does not eat into the bed above it.
        let mut edge = vec![f32::INFINITY; heights.len()];
        let mut owner = vec![0; heights.len()];
        let mut cut = Cut {
            before: heights.to_vec(),
            ground: heights,
            edge: &mut edge,
            owner: &mut owner,
            water: &mut water,
        };
        for (i, river) in rivers.iter().enumerate() {
            for pair in river.points.windows(2) {
                cut.along(config, side, pair, i as u8);
            }
        }
    }
    Carved { rivers, water }
}

/// The ground while rivers are cut into it, one value per sample.
struct Cut<'a> {
    before: Vec<f32>,
    ground: &'a mut [f32],
    edge: &'a mut [f32],
    /// The river that the edge belongs to.
    owner: &'a mut [u8],
    water: &'a mut [f32],
}

impl Cut<'_> {
    /// Lowers the ground around one piece of a river.
    fn along(&mut self, config: &WorldConfig, side: usize, pair: &[RiverPoint], river: u8) {
        let (a, b) = (pair[0], pair[1]);
        let reach = a.half_width.max(b.half_width) + CUT;
        let index = |v: f32| {
            let i = (v + config.half_size()) / config.spacing;
            i.clamp(0.0, (side - 1) as f32) as usize
        };
        let along = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
        let length2 = (along[0] * along[0] + along[1] * along[1]).max(1e-6);
        let columns = index(a.at[0].min(b.at[0]) - reach)..=index(a.at[0].max(b.at[0]) + reach);
        for iz in index(a.at[1].min(b.at[1]) - reach)..=index(a.at[1].max(b.at[1]) + reach) {
            for ix in columns.clone() {
                let x = ix as f32 * config.spacing - config.half_size();
                let z = iz as f32 * config.spacing - config.half_size();
                let (dx, dz) = (x - a.at[0], z - a.at[1]);
                let t = ((dx * along[0] + dz * along[1]) / length2).clamp(0.0, 1.0);
                let distance = (dx - along[0] * t).hypot(dz - along[1] * t);
                let half_width = a.half_width + (b.half_width - a.half_width) * t;
                let beyond = distance - half_width;
                let i = iz * side + ix;
                if beyond > CUT {
                    continue;
                }
                // A fall is over within a metre.
                let down = if a.falls { (t * 2.2).min(1.0) } else { t };
                let level = a.level + (b.level - a.level) * down;
                let nearer = if self.owner[i] != river && beyond < 0.0 && self.edge[i] < 0.0 {
                    // Where two rivers meet, the lower one takes the water.
                    level < self.water[i]
                } else {
                    beyond < self.edge[i]
                };
                if !nearer {
                    continue;
                }
                self.edge[i] = beyond;
                self.owner[i] = river;
                let most = if beyond < 0.0 {
                    let across = distance / half_width;
                    let depth = 0.55 + 0.22 * half_width;
                    level - depth * (1.0 - across * across * across)
                } else {
                    level + bank(beyond)
                };
                self.ground[i] = self.before[i].min(most);
                if (0.0..1.8).contains(&beyond) {
                    // A hollow in the bank would let the water out.
                    self.ground[i] = self.ground[i].max(level + 0.12);
                }
                // Reaches under the banks, so that the shore can be drawn between two samples.
                self.water[i] = if beyond < 1.5 {
                    level
                } else {
                    f32::NEG_INFINITY
                };
            }
        }
    }
}

/// How high above the water the ground may be, this far from its edge.
fn bank(beyond: f32) -> f32 {
    let steep = (beyond - BANK_WIDTH).max(0.0);
    beyond.min(BANK_WIDTH) * BANK + steep * GORGE
}

/// Where water runs, on a grid of every `stride`th sample.
struct Drainage {
    /// Nodes along one side.
    side: usize,
    stride: usize,
    spacing: f32,
    half_size: f32,
    heights: Vec<f32>,
    /// The next node on the way to the sea.
    down: Vec<usize>,
    /// Nodes whose water passes here.
    area: Vec<u32>,
}

impl Drainage {
    fn new(config: &WorldConfig, heights: &[f32]) -> Self {
        let stride = (config.cells as usize).div_ceil(256);
        let samples = config.samples_per_side();
        let side = config.cells as usize / stride + 1;
        let nodes = (0..side * side)
            .map(|i| heights[(i / side) * stride * samples + (i % side) * stride])
            .collect();
        let mut this = Self {
            side,
            stride,
            spacing: config.spacing,
            half_size: config.half_size(),
            heights: nodes,
            down: vec![usize::MAX; side * side],
            area: vec![1; side * side],
        };
        this.drain();
        this
    }

    /// Floods the land from the border upwards. Each node drains to the one it was reached from.
    fn drain(&mut self) {
        let side = self.side;
        // Heights as whole millimetres, which have a total order.
        let key = |h: f32| (h * 1000.0) as i64;
        let mut heap = BinaryHeap::new();
        let mut order = Vec::with_capacity(side * side);
        for i in 0..side * side {
            let (x, z) = (i % side, i / side);
            if x == 0 || z == 0 || x + 1 == side || z + 1 == side {
                self.down[i] = i;
                heap.push(Reverse((key(self.heights[i]), i)));
            }
        }
        while let Some(Reverse((level, i))) = heap.pop() {
            order.push(i);
            for next in around(i, side) {
                if self.down[next] == usize::MAX {
                    self.down[next] = i;
                    heap.push(Reverse((key(self.heights[next]).max(level), next)));
                }
            }
        }
        for &i in order.iter().rev() {
            if self.down[i] != i {
                self.area[self.down[i]] += self.area[i];
            }
        }
    }

    fn place(&self, i: usize) -> [f32; 2] {
        let at = |k: usize| (k * self.stride) as f32 * self.spacing - self.half_size;
        [at(i % self.side), at(i / self.side)]
    }

    /// The `count` largest rivers that lie apart, each from its spring to the sea, and after
    /// each of them the largest stream that joins it.
    fn courses(&self, count: usize) -> Vec<Vec<[f32; 2]>> {
        let is_sea = |i: usize| self.heights[i] <= SEA_LEVEL;
        let mut mouths: Vec<usize> = (0..self.heights.len())
            .filter(|&i| !is_sea(i) && is_sea(self.down[i]))
            .collect();
        mouths.sort_by_key(|&i| (Reverse(self.area[i]), i));
        let mut chosen: Vec<usize> = Vec::new();
        let mut courses = Vec::new();
        for mouth in mouths {
            if chosen.len() >= count {
                break;
            }
            let at = self.place(mouth);
            let near = chosen.iter().any(|&other| {
                let other = self.place(other);
                (at[0] - other[0]).hypot(at[1] - other[1]) < 0.22 * self.half_size
            });
            if near {
                continue;
            }
            let main = self.upstream(mouth, 28);
            // A brook without a hill behind it is not worth a river.
            if self.heights[main[main.len() - 1]] < 14.0 {
                continue;
            }
            chosen.push(mouth);
            let branch = (main.iter().skip(8))
                .flat_map(|&i| self.uphill(i).filter(|next| !main.contains(next)))
                .max_by_key(|&i| (self.area[i], Reverse(i)))
                .filter(|&i| self.area[i] > 120);
            // On into the sea, as far as low tide goes.
            let mut course: Vec<usize> = main.iter().rev().copied().collect();
            let mut last = mouth;
            while self.heights[last] > MOUTH - 1.0 && self.down[last] != last {
                last = self.down[last];
                course.push(last);
            }
            courses.push(course.iter().map(|&i| self.place(i)).collect());
            if let Some(branch) = branch {
                let mut course = self.upstream(branch, 28);
                course.reverse();
                course.push(self.down[branch]);
                courses.push(course.iter().map(|&i| self.place(i)).collect());
            }
        }
        courses
    }

    /// Follows the most water up to where little is left.
    fn upstream(&self, from: usize, least: u32) -> Vec<usize> {
        let mut course = vec![from];
        let mut at = from;
        while let Some(next) = (self.uphill(at))
            .max_by_key(|&i| (self.area[i], Reverse(i)))
            .filter(|&i| self.area[i] >= least)
        {
            course.push(next);
            at = next;
        }
        course
    }

    /// The nodes that drain into this one.
    fn uphill(&self, i: usize) -> impl Iterator<Item = usize> {
        around(i, self.side).filter(move |&next| next != i && self.down[next] == i)
    }
}

/// The up to eight neighbours of a node, always in the same order.
fn around(i: usize, side: usize) -> impl Iterator<Item = usize> {
    let (x, z) = (i % side, i / side);
    [
        (0, -1),
        (-1, 0),
        (1, 0),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ]
    .into_iter()
    .filter_map(move |(dx, dz)| {
        let x = x.checked_add_signed(dx).filter(|&x| x < side)?;
        let z = z.checked_add_signed(dz).filter(|&z| z < side)?;
        Some(z * side + x)
    })
}

/// Rounds off a course, gives it bends, and works out where its water stands.
fn flow(config: &WorldConfig, heights: &[f32], course: &[[f32; 2]], others: &[River]) -> River {
    let side = config.samples_per_side();
    let height = |at: [f32; 2]| {
        let index = |v: f32| {
            let i = (v + config.half_size()) / config.spacing;
            (i + 0.5).clamp(0.0, (side - 1) as f32) as usize
        };
        heights[index(at[1]) * side + index(at[0])]
    };
    let places = resampled(&smoothed(course));
    let count = places.len();
    let mut points: Vec<RiverPoint> = Vec::with_capacity(count);
    let mut level = f32::INFINITY;
    for (i, &at) in places.iter().enumerate() {
        let before = places[i.saturating_sub(1)];
        let after = places[(i + 1).min(count - 1)];
        let length = (after[0] - before[0]).hypot(after[1] - before[1]).max(1e-3);
        let across = [
            -(after[1] - before[1]) / length,
            (after[0] - before[0]) / length,
        ];
        let s = i as f32 * STEP;
        let half_width = (1.5 + s * 0.0045).min(5.5) * (1.0 + 0.16 * (s * 0.071).sin());
        // The lowest ground over its whole width, so that the water is never above its banks.
        let lowest = (-3..=3)
            .map(|k| {
                let aside = k as f32 / 3.0 * (half_width + 2.5);
                height([at[0] + across[0] * aside, at[1] + across[1] * aside])
            })
            .fold(f32::INFINITY, f32::min);
        level = level.min(lowest - FREEBOARD);
        if level < MOUTH {
            break;
        }
        points.push(RiverPoint {
            at,
            level,
            half_width,
            falls: false,
        });
        // A stream ends in the river that it reaches.
        let joined = (others.iter().flat_map(|river| &river.points))
            .find(|p| (p.at[0] - at[0]).hypot(p.at[1] - at[1]) < p.half_width * 0.6);
        if let Some(end) = joined {
            for point in &mut points {
                point.level = point.level.max(end.level);
            }
            break;
        }
    }
    make_falls(&mut points);
    River { points }
}

/// Gathers steep pieces into single drops with a calm run below each.
fn make_falls(points: &mut [RiverPoint]) {
    let last = points.len().saturating_sub(1);
    let mut i = 1;
    while i + FALL_RUN < last {
        let top = points[i].level;
        if top - points[i + FALL_RUN].level < FALL_DROP {
            i += 1;
            continue;
        }
        let mut end = i + FALL_RUN;
        while end + FALL_RUN < last
            && points[end].level - points[end + FALL_RUN].level > FALL_DROP * 0.8
            && top - points[end + 1].level < FALL_MAX
        {
            end += 1;
        }
        let bottom = points[end].level;
        for point in &mut points[i + 1..=end] {
            point.level = bottom;
            // A pool below the drop.
            point.half_width *= 1.25;
        }
        points[i].falls = true;
        i = end + 1;
    }
}

/// Averages out the corners of the grid that a course was found on.
fn smoothed(course: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut places = course.to_vec();
    for _ in 0..4 {
        let before = places.clone();
        for i in 1..places.len().saturating_sub(1) {
            for axis in 0..2 {
                places[i][axis] =
                    0.25 * before[i - 1][axis] + 0.5 * before[i][axis] + 0.25 * before[i + 1][axis];
            }
        }
    }
    places
}

/// Points at equal distances along a course.
fn resampled(course: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut places = Vec::new();
    let mut left = 0.0;
    for pair in course.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let mut at = left;
        while at < length {
            let t = at / length;
            places.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            at += STEP;
        }
        left = at - length;
    }
    places
}
