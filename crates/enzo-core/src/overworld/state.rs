//! Overworld runtime state and pathing.

use std::collections::{BTreeSet, VecDeque};

use super::map::OverworldMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverworldState {
    pub current_map: String,
    pub cursor: (usize, usize),
    pub cleared_stages: BTreeSet<String>,
    pub pending_path: Vec<(usize, usize)>,
}

impl OverworldState {
    pub fn new(current_map: impl Into<String>, cursor: (usize, usize)) -> Self {
        Self {
            current_map: current_map.into(),
            cursor,
            cleared_stages: BTreeSet::new(),
            pending_path: Vec::new(),
        }
    }

    pub fn is_cleared(&self, stage_id: &str) -> bool {
        self.cleared_stages.contains(stage_id)
    }
    pub fn mark_cleared(&mut self, stage_id: impl Into<String>) {
        self.cleared_stages.insert(stage_id.into());
    }

    pub fn can_enter<'a>(
        &self,
        map: &'a OverworldMap,
    ) -> Option<&'a super::map::OverworldStageDef> {
        let stage = map.stage_at(self.cursor.0, self.cursor.1)?;
        if stage.is_unlocked_by(&self.cleared_stages) || self.is_cleared(&stage.id) {
            Some(stage)
        } else {
            None
        }
    }

    pub fn step_toward(&mut self, map: &OverworldMap) {
        if let Some(next) = self.pending_path.first().copied() {
            if map.is_walkable(next.0, next.1, &self.cleared_stages) {
                self.cursor = next;
                self.pending_path.remove(0);
            } else {
                self.pending_path.clear();
            }
        }
    }

    pub fn try_step(&mut self, dx: i32, dy: i32, map: &OverworldMap) -> bool {
        let nx = self.cursor.0 as i32 + dx;
        let ny = self.cursor.1 as i32 + dy;
        if nx < 0 || ny < 0 {
            return false;
        }
        let (nx, ny) = (nx as usize, ny as usize);
        if map.is_walkable(nx, ny, &self.cleared_stages) {
            self.cursor = (nx, ny);
            self.pending_path.clear();
            return true;
        }
        false
    }

    pub fn set_path_to(&mut self, target: (usize, usize), map: &OverworldMap) {
        self.pending_path =
            find_path(self.cursor, target, map, &self.cleared_stages).unwrap_or_default();
    }
}

pub fn find_path(
    start: (usize, usize),
    goal: (usize, usize),
    map: &OverworldMap,
    cleared: &BTreeSet<String>,
) -> Option<Vec<(usize, usize)>> {
    if start == goal {
        return Some(Vec::new());
    }
    if !map.is_walkable(goal.0, goal.1, cleared) {
        return None;
    }
    let w = map.width();
    let h = map.height();
    let mut prev: Vec<Option<(usize, usize)>> = vec![None; w * h];
    let mut seen = vec![false; w * h];
    let mut q: VecDeque<(usize, usize)> = VecDeque::new();
    q.push_back(start);
    seen[start.1 * w + start.0] = true;
    let dirs = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)];
    while let Some(cur) = q.pop_front() {
        for (dx, dy) in dirs {
            let nx = cur.0 as i32 + dx;
            let ny = cur.1 as i32 + dy;
            if nx < 0 || ny < 0 {
                continue;
            }
            let (nx, ny) = (nx as usize, ny as usize);
            if nx >= w || ny >= h {
                continue;
            }
            let idx = ny * w + nx;
            if seen[idx] || !map.is_walkable(nx, ny, cleared) {
                continue;
            }
            seen[idx] = true;
            prev[idx] = Some(cur);
            if (nx, ny) == goal {
                // reconstruct
                let mut out = Vec::new();
                let mut c = (nx, ny);
                while c != start {
                    out.push(c);
                    c = prev[c.1 * w + c.0]?;
                }
                out.reverse();
                return Some(out);
            }
            q.push_back((nx, ny));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overworld::map::OverworldMap;

    const MAP: &str = r#"
name: World 1
[legend]
. = ow:grass
p = ow:path
1 = ow:stage
2 = ow:stage
[stages]
2,1: id=level1 level=assets/levels/level1.txt name=1-1 unlock=
3,1: id=level2 level=assets/levels/level2.txt name=1-2 unlock=level1
[map]
.....
.p12.
.....
"#;

    #[test]
    fn pathfinding_and_click_to_walk() {
        let map = OverworldMap::parse(MAP).unwrap();
        let mut state = OverworldState::new("world1", (2, 1));
        state.cleared_stages.insert("level1".to_owned());
        state.set_path_to((3, 1), &map);
        assert_eq!(state.pending_path, vec![(3, 1)]);
        state.step_toward(&map);
        assert_eq!(state.cursor, (3, 1));
        assert!(state.can_enter(&map).is_some());
    }
}
