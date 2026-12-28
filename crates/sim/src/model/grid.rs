//! Finds the trees and rocks near a place without looking at all of them.

use glam::Vec2;

use super::Node;

/// Side of one square, in metres.
const CELL: f32 = 8.0;

/// Which nodes stand in which square. It is worked out from the nodes and holds nothing of its
/// own, so it is never saved, and two states that differ only in it are equal.
#[derive(Debug, Clone, Default)]
pub struct NodeGrid {
    /// The lowest corner, in cells.
    corner: [i32; 2],
    side: [i32; 2],
    /// Where the nodes of each square start in `order`.
    starts: Vec<u32>,
    order: Vec<u32>,
}

impl PartialEq for NodeGrid {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

fn cell(v: f32) -> i32 {
    (v / CELL).floor() as i32
}

impl NodeGrid {
    pub fn new(nodes: &[Node]) -> Self {
        let place = |node: &Node| [cell(node.position.x), cell(node.position.z)];
        let mut low = [i32::MAX; 2];
        let mut high = [i32::MIN; 2];
        for node in nodes {
            for (axis, at) in place(node).into_iter().enumerate() {
                low[axis] = low[axis].min(at);
                high[axis] = high[axis].max(at);
            }
        }
        if nodes.is_empty() {
            return Self::default();
        }
        let side = [high[0] - low[0] + 1, high[1] - low[1] + 1];
        let index = |node: &Node| {
            let [x, z] = place(node);
            ((z - low[1]) * side[0] + x - low[0]) as usize
        };
        let mut starts = vec![0; (side[0] * side[1]) as usize + 1];
        for node in nodes {
            starts[index(node) + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut next = starts.clone();
        let mut order = vec![0; nodes.len()];
        for (i, node) in nodes.iter().enumerate() {
            let slot = &mut next[index(node)];
            order[*slot as usize] = i as u32;
            *slot += 1;
        }
        Self {
            corner: low,
            side,
            starts,
            order,
        }
    }

    /// The indices of all nodes within `reach` of a place, and of some that are a little
    /// further away. `count` is how many nodes there are: those that came after the grid was
    /// made are always included, and all of them if some are gone.
    pub fn near(&self, at: Vec2, reach: f32, count: usize) -> impl Iterator<Item = usize> {
        let known = if self.order.len() <= count {
            self.order.len()
        } else {
            0
        };
        let range = |axis: usize, v: f32| {
            let first = (cell(v - reach) - self.corner[axis]).max(0);
            let last = (cell(v + reach) - self.corner[axis]).min(self.side[axis] - 1);
            first..=if known > 0 { last } else { -1 }
        };
        let columns = range(0, at.x);
        range(1, at.y)
            .flat_map(move |z| {
                columns
                    .clone()
                    .map(move |x| (z * self.side[0] + x) as usize)
            })
            .flat_map(|square| {
                &self.order[self.starts[square] as usize..self.starts[square + 1] as usize]
            })
            .map(|&i| i as usize)
            .chain(known..count)
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec3, Vec3Swizzles};

    use super::*;
    use crate::model::NodeKind;

    fn nodes() -> Vec<Node> {
        (0..900)
            .map(|i| Node {
                kind: NodeKind::Rock,
                position: Vec3::new((i * 37 % 211) as f32 - 90.0, 0.0, (i * 53 % 173) as f32),
                hp: 1.0,
                back_on_day: 0,
            })
            .collect()
    }

    #[test]
    fn everything_in_reach_is_found_once() {
        let mut nodes = nodes();
        let grid = NodeGrid::new(&nodes);
        nodes.push(nodes[5].clone());
        for count in [nodes.len(), nodes.len() - 1, 400] {
            let nodes = &nodes[..count];
            for (x, z, reach) in [(0.0, 0.0, 3.0), (-90.0, 80.0, 20.0), (500.0, 0.0, 9.0)] {
                let at = Vec2::new(x, z);
                let mut found: Vec<usize> = grid.near(at, reach, count).collect();
                found.sort_unstable();
                assert!(found.windows(2).all(|pair| pair[0] < pair[1]));
                for (i, node) in nodes.iter().enumerate() {
                    if node.position.xz().distance(at) <= reach {
                        assert!(found.contains(&i));
                    }
                }
            }
        }
        assert_eq!(NodeGrid::default().near(Vec2::ZERO, 5.0, 0).count(), 0);
        assert_eq!(NodeGrid::default().near(Vec2::ZERO, 5.0, 3).count(), 3);
    }
}
