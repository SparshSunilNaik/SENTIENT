//! Tile map, procedural block layout and deterministic A* pathfinding.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Arc;

pub const BLOCK: i32 = 8; // interior size of a city block
pub const PITCH: i32 = BLOCK + 1; // block + one road tile

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[repr(u8)]
pub enum Tile {
    Grass = 0,
    Road = 1,
    Plaza = 2,
    Park = 3,
    Building = 4,
    Water = 5,
}

impl Tile {
    pub fn walkable(self) -> bool {
        matches!(self, Tile::Road | Tile::Plaza | Tile::Park)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Facing {
    North,
    East,
    South,
    West,
}

/// A rectangular lot inside a block, facing a road.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lot {
    pub block: (i32, i32),
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub facing: Facing,
    /// Distance of the block from the city centre in block units (for zoning).
    pub centrality: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Decor {
    TreeRound,
    TreePine,
    TreeBlossom,
    Bush,
    Lamp,
    Bench,
    Fountain,
    Flowers,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DecorItem {
    pub x: i32,
    pub y: i32,
    pub kind: Decor,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TileMap {
    pub width: i32,
    pub height: i32,
    pub tiles: Vec<Tile>,
    pub decor: Vec<DecorItem>,
    pub blocks_x: i32,
    pub blocks_y: i32,
    #[serde(skip)]
    cache: PathCache,
}

#[derive(Clone, Debug, Default)]
struct PathCache {
    map: HashMap<(u32, u32), Option<Arc<Vec<u32>>>>,
    hits: u64,
    misses: u64,
}

const PATH_CACHE_LIMIT: usize = 8192;

#[derive(Copy, Clone, Eq, PartialEq)]
struct Node {
    f: u32,
    g: u32,
    idx: u32,
}

impl Ord for Node {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap on f, then prefer larger g (closer to goal), then lower idx: fully deterministic.
        other
            .f
            .cmp(&self.f)
            .then_with(|| self.g.cmp(&other.g))
            .then_with(|| other.idx.cmp(&self.idx))
    }
}
impl PartialOrd for Node {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl TileMap {
    pub fn new(width: i32, height: i32) -> Self {
        TileMap {
            width,
            height,
            tiles: vec![Tile::Grass; (width * height) as usize],
            decor: Vec::new(),
            blocks_x: 0,
            blocks_y: 0,
            cache: PathCache::default(),
        }
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }

    #[inline]
    pub fn idx(&self, x: i32, y: i32) -> u32 {
        (y * self.width + x) as u32
    }

    #[inline]
    pub fn xy(&self, idx: u32) -> (i32, i32) {
        (idx as i32 % self.width, idx as i32 / self.width)
    }

    pub fn get(&self, x: i32, y: i32) -> Tile {
        if self.in_bounds(x, y) {
            self.tiles[self.idx(x, y) as usize]
        } else {
            Tile::Water
        }
    }

    pub fn set(&mut self, x: i32, y: i32, t: Tile) {
        if self.in_bounds(x, y) {
            let i = self.idx(x, y) as usize;
            self.tiles[i] = t;
            self.invalidate_paths();
        }
    }

    pub fn invalidate_paths(&mut self) {
        self.cache.map.clear();
    }

    pub fn cache_stats(&self) -> (u64, u64, usize) {
        (self.cache.hits, self.cache.misses, self.cache.map.len())
    }

    /// Lay out the road grid for a city of `bx` × `by` blocks and return candidate lots.
    pub fn generate_grid(bx: i32, by: i32, rng: &mut Rng) -> (TileMap, Vec<Lot>) {
        let width = bx * PITCH + 1;
        let height = by * PITCH + 1;
        let mut m = TileMap::new(width, height);
        m.blocks_x = bx;
        m.blocks_y = by;
        for y in 0..height {
            for x in 0..width {
                if x % PITCH == 0 || y % PITCH == 0 {
                    let i = m.idx(x, y) as usize;
                    m.tiles[i] = Tile::Road;
                }
            }
        }
        let cx = (bx as f32 - 1.0) / 2.0;
        let cy = (by as f32 - 1.0) / 2.0;
        let mut lots = Vec::new();
        for j in 0..by {
            for i in 0..bx {
                let ox = i * PITCH + 1;
                let oy = j * PITCH + 1;
                let centrality = ((i as f32 - cx).powi(2) + (j as f32 - cy).powi(2)).sqrt();
                // Four 4x4 quadrants per block, each facing an outer road.
                let half = BLOCK / 2;
                for q in 0..4 {
                    let qx = ox + (q % 2) * half;
                    let qy = oy + (q / 2) * half;
                    // Corner quadrants touch two roads; pick one deterministically but varied.
                    let options = match q {
                        0 => [Facing::North, Facing::West],
                        1 => [Facing::North, Facing::East],
                        2 => [Facing::South, Facing::West],
                        _ => [Facing::South, Facing::East],
                    };
                    let facing = options[rng.usize(2)];
                    lots.push(Lot {
                        block: (i, j),
                        x: qx,
                        y: qy,
                        w: half,
                        h: half,
                        facing,
                        centrality,
                    });
                }
            }
        }
        (m, lots)
    }

    /// The walkable road tile in front of a door on the given building edge.
    pub fn access_for(&self, door: (i32, i32), facing: Facing) -> (i32, i32) {
        let (dx, dy) = facing_delta(facing);
        (door.0 + dx, door.1 + dy)
    }

    pub fn nearest_walkable(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        for r in 0..(self.width.max(self.height)) {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let (nx, ny) = (x + dx, y + dy);
                    if self.get(nx, ny).walkable() {
                        return Some((nx, ny));
                    }
                }
            }
        }
        None
    }

    /// Deterministic A* over walkable tiles with 4-connectivity. Returns the list of tile
    /// indices from start (exclusive) to goal (inclusive). Results are memoised.
    pub fn find_path(&mut self, from: (i32, i32), to: (i32, i32)) -> Option<Arc<Vec<u32>>> {
        if !self.in_bounds(from.0, from.1) || !self.in_bounds(to.0, to.1) {
            return None;
        }
        let key = (self.idx(from.0, from.1), self.idx(to.0, to.1));
        if let Some(p) = self.cache.map.get(&key) {
            self.cache.hits += 1;
            return p.clone();
        }
        self.cache.misses += 1;
        let result = self.astar(from, to).map(Arc::new);
        if self.cache.map.len() >= PATH_CACHE_LIMIT {
            self.cache.map.clear();
        }
        self.cache.map.insert(key, result.clone());
        result
    }

    fn astar(&self, from: (i32, i32), to: (i32, i32)) -> Option<Vec<u32>> {
        if from == to {
            return Some(Vec::new());
        }
        if !self.get(to.0, to.1).walkable() {
            return None;
        }
        // The start may be a non-walkable tile (inside a building); we allow leaving it.
        let n = (self.width * self.height) as usize;
        let mut g_score = vec![u32::MAX; n];
        let mut came = vec![u32::MAX; n];
        let start = self.idx(from.0, from.1);
        let goal = self.idx(to.0, to.1);
        let h = |i: u32| -> u32 {
            let (x, y) = self.xy(i);
            ((x - to.0).abs() + (y - to.1).abs()) as u32
        };
        let mut open = BinaryHeap::new();
        g_score[start as usize] = 0;
        open.push(Node {
            f: h(start),
            g: 0,
            idx: start,
        });
        let mut expanded = 0usize;
        while let Some(Node { g, idx, .. }) = open.pop() {
            if idx == goal {
                let mut path = Vec::new();
                let mut cur = goal;
                while cur != start {
                    path.push(cur);
                    cur = came[cur as usize];
                }
                path.reverse();
                return Some(path);
            }
            if g > g_score[idx as usize] {
                continue;
            }
            expanded += 1;
            if expanded > n * 2 {
                return None; // defensive bound
            }
            let (x, y) = self.xy(idx);
            for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                let (nx, ny) = (x + dx, y + dy);
                if !self.in_bounds(nx, ny) || !self.get(nx, ny).walkable() {
                    continue;
                }
                let ni = self.idx(nx, ny);
                // Parks and plazas are slightly slower to cross than roads, keeping traffic on streets.
                let step = if self.get(nx, ny) == Tile::Road { 2 } else { 3 };
                let ng = g + step;
                if ng < g_score[ni as usize] {
                    g_score[ni as usize] = ng;
                    came[ni as usize] = idx;
                    open.push(Node {
                        f: ng + h(ni) * 2,
                        g: ng,
                        idx: ni,
                    });
                }
            }
        }
        None
    }
}

pub fn facing_delta(f: Facing) -> (i32, i32) {
    match f {
        Facing::North => (0, -1),
        Facing::East => (1, 0),
        Facing::South => (0, 1),
        Facing::West => (-1, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_has_roads_and_lots() {
        let mut rng = Rng::new(1);
        let (m, lots) = TileMap::generate_grid(3, 2, &mut rng);
        assert_eq!(m.width, 28);
        assert_eq!(m.height, 19);
        assert_eq!(lots.len(), 24);
        assert_eq!(m.get(0, 0), Tile::Road);
        assert_eq!(m.get(1, 1), Tile::Grass);
    }

    #[test]
    fn astar_finds_shortest_road_path() {
        let mut rng = Rng::new(1);
        let (mut m, _) = TileMap::generate_grid(3, 3, &mut rng);
        let p = m.find_path((0, 0), (27, 27)).expect("path");
        // Manhattan distance on a fully connected road grid.
        assert_eq!(p.len(), 54);
        assert_eq!(*p.last().unwrap(), m.idx(27, 27));
        // cached
        let p2 = m.find_path((0, 0), (27, 27)).unwrap();
        assert!(Arc::ptr_eq(&p, &p2));
    }

    #[test]
    fn astar_reports_unreachable() {
        let mut rng = Rng::new(1);
        let (mut m, _) = TileMap::generate_grid(2, 2, &mut rng);
        // Isolate the corner tile (0,0) by removing its neighbours.
        m.set(1, 0, Tile::Grass);
        m.set(0, 1, Tile::Grass);
        assert!(m.find_path((0, 0), (18, 18)).is_none());
        assert!(m.find_path((5, 5), (5, 5)).is_some());
        // Unwalkable goal
        assert!(m.find_path((0, 9), (3, 3)).is_none());
    }

    #[test]
    fn astar_is_deterministic() {
        let mut rng = Rng::new(5);
        let (mut a, _) = TileMap::generate_grid(4, 4, &mut rng);
        let mut b = a.clone();
        let pa = a.find_path((0, 0), (36, 27)).unwrap();
        let pb = b.find_path((0, 0), (36, 27)).unwrap();
        assert_eq!(*pa, *pb);
    }
}
