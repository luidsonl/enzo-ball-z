//! Overworld text map format, parser, and runtime map.

use std::collections::BTreeMap;
use std::fmt;

use super::tile::{def_by_name, OverworldTileDef, OverworldTileId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverworldStageDef {
    pub tile: (usize, usize),
    /// Stable id (defaults to level filename stem).
    pub id: String,
    /// Level asset/path reference (metadata-driven assignment).
    pub level: String,
    pub name: String,
    pub description: String,
    /// Legacy/manual unlock requirements (still supported).
    pub unlock_requires: Vec<String>,
}

fn id_matches(cleared: &std::collections::BTreeSet<String>, id: &str) -> bool {
    if cleared.contains(id) {
        return true;
    }
    // Backward compat: 1xN <-> levelN
    if let Some(n) = id.strip_prefix("1x") {
        let legacy = format!("level{n}");
        if cleared.contains(&legacy) {
            return true;
        }
    }
    if let Some(n) = id.strip_prefix("level") {
        let modern = format!("1x{n}");
        if cleared.contains(&modern) {
            return true;
        }
    }
    false
}

impl OverworldStageDef {
    pub fn is_cleared(&self, cleared: &std::collections::BTreeSet<String>) -> bool {
        id_matches(cleared, &self.id)
    }

    pub fn is_unlocked_by(&self, cleared: &std::collections::BTreeSet<String>) -> bool {
        self.unlock_requires.iter().all(|r| id_matches(cleared, r))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverworldPathGroup {
    pub id: String,
    pub locked: bool,
    /// Unlock this group when any/all referenced levels are cleared.
    /// Format in text: unlock_on_cleared=level1,level2
    pub unlock_on_cleared: Vec<String>,
}

impl OverworldPathGroup {
    pub fn is_locked(&self, cleared: &std::collections::BTreeSet<String>) -> bool {
        if !self.locked {
            return false;
        }
        if self.unlock_on_cleared.is_empty() {
            return true;
        }
        // Event: unlock when all referenced levels are cleared.
        !self
            .unlock_on_cleared
            .iter()
            .all(|id| id_matches(cleared, id))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct OverworldMetadata {
    pub name: String,
    pub world: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverworldMap {
    width: usize,
    height: usize,
    tiles: Vec<OverworldTileId>,
    /// Per-tile path group id (for path/street tiles).
    path_groups_by_tile: Vec<Option<String>>,
    /// Tiles marked as spawn points (walkable start positions).
    spawn_points: Vec<(usize, usize)>,
    pub metadata: OverworldMetadata,
    pub stages: Vec<OverworldStageDef>,
    pub path_groups: Vec<OverworldPathGroup>,
    pub start: (usize, usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverworldError {
    Empty,
    InconsistentWidth {
        row: usize,
        expected: usize,
        found: usize,
    },
    UnknownSymbol {
        row: usize,
        col: usize,
        symbol: char,
    },
    UnknownLegendValue(String),
    MissingStart,
    InvalidStageLine(String),
    DuplicateStageId(String),
}

impl fmt::Display for OverworldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "empty overworld map"),
            Self::InconsistentWidth {
                row,
                expected,
                found,
            } => write!(f, "row {row} has {found} columns; expected {expected}"),
            Self::UnknownSymbol { row, col, symbol } => {
                write!(f, "unknown symbol '{symbol}' at ({row}, {col})")
            }
            Self::UnknownLegendValue(v) => write!(f, "unknown legend value '{v}'"),
            Self::MissingStart => write!(f, "overworld has no start/stage"),
            Self::InvalidStageLine(s) => write!(f, "invalid stage line: {s}"),
            Self::DuplicateStageId(id) => write!(f, "duplicate stage id '{id}'"),
        }
    }
}

impl std::error::Error for OverworldError {}

impl OverworldMap {
    pub fn parse(source: &str) -> Result<Self, OverworldError> {
        let source = source.replace("\r\n", "\n");
        let trimmed = source.trim_matches('\n');
        if trimmed.trim().is_empty() {
            return Err(OverworldError::Empty);
        }

        let mut metadata = OverworldMetadata::default();
        let mut legend: BTreeMap<char, OverworldTileId> = BTreeMap::new();
        let mut legend_group: BTreeMap<char, String> = BTreeMap::new();
        let mut legend_stage: BTreeMap<char, LegendStageMeta> = BTreeMap::new();
        let mut legend_spawn: BTreeMap<char, bool> = BTreeMap::new();
        for def in super::tile::TILE_DEFS {
            if let Some(sym) = def.symbol {
                legend.insert(sym, def.id);
            }
        }
        let mut stages: Vec<OverworldStageDef> = Vec::new();
        let mut path_groups: Vec<OverworldPathGroup> = Vec::new();
        let mut path_tiles: BTreeMap<(usize, usize), String> = BTreeMap::new();
        let mut grid_lines: Vec<String> = Vec::new();
        let mut section = "metadata";
        let mut start: Option<(usize, usize)> = None;

        for raw in trimmed.lines() {
            let t = raw.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let lower = t.to_ascii_lowercase();
            match lower.as_str() {
                "[metadata]" => {
                    section = "metadata";
                    continue;
                }
                "[legend]" => {
                    section = "legend";
                    continue;
                }
                "[stages]" => {
                    section = "stages";
                    continue;
                }
                "[path_groups]" | "[paths_groups]" => {
                    section = "path_groups";
                    continue;
                }
                "[paths]" | "[path_tiles]" => {
                    section = "paths";
                    continue;
                }
                "[map]" | "[grid]" => {
                    section = "map";
                    continue;
                }
                _ => {}
            }

            match section {
                "metadata" => {
                    if let Some((k, v)) = t.split_once(':') {
                        match k.trim().to_ascii_lowercase().as_str() {
                            "name" | "title" => metadata.name = v.trim().to_owned(),
                            "world" => metadata.world = v.trim().to_owned(),
                            "start" => start = parse_coord(v.trim()),
                            _ => {}
                        }
                    }
                }
                "legend" => {
                    if let Some((sym_s, val)) = t.split_once('=') {
                        let sym = sym_s.trim().chars().next().unwrap_or('.');
                        let meta = parse_legend_value(val.trim())?;
                        legend.insert(sym, meta.tile);
                        if let Some(group) = meta.group {
                            legend_group.insert(sym, group);
                        }
                        if let Some(stage_meta) = meta.stage {
                            legend_stage.insert(sym, stage_meta);
                        }
                        if meta.spawn {
                            legend_spawn.insert(sym, true);
                        }
                    }
                }
                "stages" => {
                    stages.push(parse_stage_line(t)?);
                }
                "path_groups" => {
                    path_groups.push(parse_path_group_line(t)?);
                }
                "paths" => {
                    let (coord, group) = parse_path_tile_line(t)?;
                    path_tiles.insert(coord, group);
                }
                "map" => grid_lines.push(raw.trim_end_matches('\r').to_owned()),
                _ => {}
            }
        }

        if grid_lines.is_empty() {
            return Err(OverworldError::Empty);
        }
        let width = grid_lines[0].chars().count();
        let height = grid_lines.len();
        let mut tiles = vec![OverworldTileId::Empty; width * height];
        let mut legend_group_by_tile: Vec<Option<String>> = vec![None; width * height];
        let mut stage_from_legend: Vec<OverworldStageDef> = Vec::new();
        let mut spawn_points: Vec<(usize, usize)> = Vec::new();
        for (row, line) in grid_lines.iter().enumerate() {
            let found = line.chars().count();
            if found != width {
                return Err(OverworldError::InconsistentWidth {
                    row,
                    expected: width,
                    found,
                });
            }
            for (col, symbol) in line.chars().enumerate() {
                let Some(id) = legend.get(&symbol).copied() else {
                    return Err(OverworldError::UnknownSymbol { row, col, symbol });
                };
                tiles[row * width + col] = id;
                if let Some(group) = legend_group.get(&symbol) {
                    legend_group_by_tile[row * width + col] = Some(group.clone());
                }
                if id == OverworldTileId::Stage {
                    if let Some(meta) = legend_stage.get(&symbol) {
                        stage_from_legend.push(OverworldStageDef {
                            tile: (col, row),
                            id: meta.id.clone(),
                            level: meta.level.clone(),
                            name: meta.name.clone(),
                            description: meta.description.clone(),
                            unlock_requires: Vec::new(),
                        });
                    }
                }
                if legend_spawn.get(&symbol).copied().unwrap_or(false) {
                    spawn_points.push((col, row));
                }
            }
        }

        // Merge legend-declared stages (only when tile has no explicit [stages] entry).
        for sdef in stage_from_legend {
            if !stages.iter().any(|s| s.tile == sdef.tile) {
                stages.push(sdef);
            }
        }

        // normalize stages
        let mut seen = std::collections::BTreeSet::new();
        for stage in &mut stages {
            if stage.id.is_empty() {
                stage.id = filename_stem(&stage.level);
            }
            if stage.name.is_empty() {
                stage.name = stage.id.clone();
            }
            if !seen.insert(stage.id.clone()) {
                return Err(OverworldError::DuplicateStageId(stage.id.clone()));
            }
            if stage.tile.0 >= width || stage.tile.1 >= height {
                return Err(OverworldError::InvalidStageLine(format!(
                    "out of bounds: {:?}",
                    stage.tile
                )));
            }
        }
        for stage in &stages {
            let idx = stage.tile.1 * width + stage.tile.0;
            if tiles[idx] != OverworldTileId::Stage {
                return Err(OverworldError::InvalidStageLine(format!(
                    "stage '{}' not on stage tile",
                    stage.id
                )));
            }
        }

        // Ensure a default path group exists for path/street tiles.
        if !path_groups.iter().any(|g| g.id == "default") {
            path_groups.push(OverworldPathGroup {
                id: "default".to_owned(),
                locked: false,
                unlock_on_cleared: Vec::new(),
            });
        }

        let mut path_groups_by_tile: Vec<Option<String>> = vec![None; width * height];
        for y in 0..height {
            for x in 0..width {
                let id = tiles[y * width + x];
                if matches!(id, OverworldTileId::Path | OverworldTileId::Street) {
                    let group = path_tiles
                        .get(&(x, y))
                        .cloned()
                        .or_else(|| legend_group_by_tile[y * width + x].clone())
                        .unwrap_or_else(|| "default".to_owned());
                    path_groups_by_tile[y * width + x] = Some(group);
                }
            }
        }

        let start = start
            .or_else(|| spawn_points.first().copied())
            .or_else(|| {
                stages
                    .iter()
                    .find(|s| s.id == "1x1" || s.id == "level1")
                    .map(|s| s.tile)
            })
            .or_else(|| stages.first().map(|s| s.tile))
            .ok_or(OverworldError::MissingStart)?;
        if start.0 >= width || start.1 >= height {
            return Err(OverworldError::MissingStart);
        }

        Ok(Self {
            width,
            height,
            tiles,
            path_groups_by_tile,
            spawn_points,
            metadata,
            stages,
            path_groups,
            start,
        })
    }

    pub fn width(&self) -> usize {
        self.width
    }
    pub fn height(&self) -> usize {
        self.height
    }
    pub fn tile(&self, x: usize, y: usize) -> OverworldTileId {
        if x >= self.width || y >= self.height {
            OverworldTileId::Empty
        } else {
            self.tiles[y * self.width + x]
        }
    }
    pub fn def_at(&self, x: usize, y: usize) -> &'static OverworldTileDef {
        super::tile::def_by_id(self.tile(x, y))
    }
    pub fn stage_at(&self, x: usize, y: usize) -> Option<&OverworldStageDef> {
        self.stages.iter().find(|s| s.tile == (x, y))
    }
    pub fn stage_by_id(&self, id: &str) -> Option<&OverworldStageDef> {
        self.stages.iter().find(|s| s.id == id)
    }
    pub fn path_group_for_tile(&self, x: usize, y: usize) -> Option<&OverworldPathGroup> {
        let id = self.path_groups_by_tile.get(y * self.width + x)?.as_ref()?;
        self.path_groups.iter().find(|g| &g.id == id)
    }

    pub fn is_spawn_point(&self, x: usize, y: usize) -> bool {
        self.spawn_points.contains(&(x, y))
    }

    pub fn is_walkable(
        &self,
        x: usize,
        y: usize,
        cleared: &std::collections::BTreeSet<String>,
    ) -> bool {
        if self.is_spawn_point(x, y) {
            return true;
        }
        let def = self.def_at(x, y);
        if !def.walkable {
            return false;
        }
        if def.id == OverworldTileId::Stage {
            // Stages are always passable/enterable; progression lock is on paths.
            return self.stage_at(x, y).is_some();
        }
        if matches!(def.id, OverworldTileId::Path | OverworldTileId::Street) {
            if let Some(group) = self.path_group_for_tile(x, y) {
                return !group.is_locked(cleared);
            }
        }
        true
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct LegendStageMeta {
    id: String,
    level: String,
    name: String,
    description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LegendMeta {
    tile: OverworldTileId,
    group: Option<String>,
    stage: Option<LegendStageMeta>,
    spawn: bool,
}

fn parse_legend_value(value: &str) -> Result<LegendMeta, OverworldError> {
    let mut parts = value.split_whitespace();
    let first = parts.next().unwrap_or_default().trim();
    let v = first.strip_prefix("ow:").unwrap_or(first);
    let id = def_by_name(v)
        .map(|d| d.id)
        .ok_or_else(|| OverworldError::UnknownLegendValue(v.to_owned()))?;
    let mut group = None;
    let mut stage = LegendStageMeta::default();
    let mut has_stage_meta = false;
    let mut spawn = false;
    for part in parts {
        if let Some((k, val)) = part.split_once('=') {
            let k = k.trim().to_ascii_lowercase();
            let val = val.trim().to_owned();
            match k.as_str() {
                "group" => {
                    if !val.is_empty() {
                        group = Some(val);
                    }
                }
                "id" => {
                    stage.id = val;
                    has_stage_meta = true;
                }
                "level" => {
                    stage.level = val;
                    has_stage_meta = true;
                }
                "name" | "label" => {
                    stage.name = val;
                    has_stage_meta = true;
                }
                "description" | "desc" => {
                    stage.description = val;
                    has_stage_meta = true;
                }
                "spawn" => {
                    spawn = matches!(val.to_ascii_lowercase().as_str(), "true" | "1" | "yes");
                }
                _ => {}
            }
        }
    }
    let stage = if has_stage_meta { Some(stage) } else { None };
    Ok(LegendMeta {
        tile: id,
        group,
        stage,
        spawn,
    })
}

fn parse_coord(s: &str) -> Option<(usize, usize)> {
    let (a, b) = s.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn parse_path_group_line(line: &str) -> Result<OverworldPathGroup, OverworldError> {
    // Format: group_id: locked=true unlock_on_cleared=level1,level2
    let (id, rest) = line
        .split_once(':')
        .ok_or_else(|| OverworldError::InvalidStageLine(line.to_owned()))?;
    let id = id.trim().to_owned();
    if id.is_empty() {
        return Err(OverworldError::InvalidStageLine(line.to_owned()));
    }
    let mut locked = false;
    let mut unlock_on_cleared: Vec<String> = Vec::new();
    for part in rest.split_whitespace() {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        match k.trim().to_ascii_lowercase().as_str() {
            "locked" => {
                locked = matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes")
            }
            "unlock_on_cleared" | "unlock_on_clear" | "unlock_when_cleared" | "when_cleared" => {
                unlock_on_cleared = v
                    .split(',')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_owned())
                    .collect();
            }
            _ => {}
        }
    }
    Ok(OverworldPathGroup {
        id,
        locked,
        unlock_on_cleared,
    })
}

fn parse_path_tile_line(line: &str) -> Result<((usize, usize), String), OverworldError> {
    // Format: col,row: group=group_id  (or just col,row: group_id)
    let (coord, rest) = line
        .split_once(':')
        .ok_or_else(|| OverworldError::InvalidStageLine(line.to_owned()))?;
    let tile =
        parse_coord(coord).ok_or_else(|| OverworldError::InvalidStageLine(line.to_owned()))?;
    let rest = rest.trim();
    let group = if let Some((k, v)) = rest.split_once('=') {
        if k.trim().eq_ignore_ascii_case("group") {
            v.trim().to_owned()
        } else {
            rest.to_owned()
        }
    } else {
        rest.to_owned()
    };
    if group.is_empty() {
        return Err(OverworldError::InvalidStageLine(line.to_owned()));
    }
    Ok((tile, group))
}

fn parse_stage_line(line: &str) -> Result<OverworldStageDef, OverworldError> {
    // Format: col,row: id=level1 level=assets/levels/level1.txt name=1-1 unlock=a,b
    let (coord, rest) = line
        .split_once(':')
        .ok_or_else(|| OverworldError::InvalidStageLine(line.to_owned()))?;
    let tile =
        parse_coord(coord).ok_or_else(|| OverworldError::InvalidStageLine(line.to_owned()))?;
    let mut id = String::new();
    let mut level = String::new();
    let mut name = String::new();
    let mut description = String::new();
    let mut unlock_requires: Vec<String> = Vec::new();
    for part in rest.split_whitespace() {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        match k.trim().to_ascii_lowercase().as_str() {
            "id" => id = v.trim().to_owned(),
            "level" => level = v.trim().to_owned(),
            "name" | "label" => name = v.trim().to_owned(),
            "description" | "desc" => description = v.trim().to_owned(),
            "unlock" | "requires" => {
                unlock_requires = v
                    .split(',')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_owned())
                    .collect();
            }
            _ => {}
        }
    }
    if level.is_empty() {
        return Err(OverworldError::InvalidStageLine(line.to_owned()));
    }
    if id.is_empty() {
        id = filename_stem(&level);
    }
    if name.is_empty() {
        name = id.clone();
    }
    Ok(OverworldStageDef {
        tile,
        id,
        level,
        name,
        description,
        unlock_requires,
    })
}

fn filename_stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.rsplit('\\').next().unwrap_or(name);
    name.strip_suffix(".txt")
        .or_else(|| name.strip_suffix(".tmx"))
        .unwrap_or(name)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const MAP: &str = r#"
name: World 1
world: green_hills

[legend]
. = ow:grass
p = ow:path
1 = ow:stage
2 = ow:stage

[stages]
2,1: id=level1 level=assets/levels/level1.txt name=1-1 unlock=
3,1: level=assets/levels/level2.txt name=1-2 unlock=level1

[map]
.....
.p12.
.....
"#;

    #[test]
    fn parse_overworld_and_stage_id_defaults_from_filename() {
        let map = OverworldMap::parse(MAP).unwrap();
        assert_eq!(map.stages.len(), 2);
        assert_eq!(map.stages[0].id, "level1");
        assert_eq!(map.stages[1].id, "level2"); // default from filename
        assert_eq!(map.stages[1].unlock_requires, vec!["level1".to_owned()]);
    }

    #[test]
    fn stages_are_always_walkable_but_paths_can_be_locked() {
        let map = OverworldMap::parse(MAP).unwrap();
        let cleared = BTreeSet::new();
        // stages are not locked anymore
        assert!(map.is_walkable(2, 1, &cleared));
        assert!(map.is_walkable(3, 1, &cleared));
    }

    #[test]
    fn spawn_point_can_be_declared_in_legend() {
        const MAP: &str = r#"
[legend]
. = ow:grass
p = ow:path
H = ow:house spawn=true
1 = ow:stage id=level1 level=assets/levels/level1.txt name=1

[map]
Hp1
"#;
        let map = OverworldMap::parse(MAP).unwrap();
        assert_eq!(map.start, (0, 0));
        assert!(map.is_walkable(0, 0, &BTreeSet::new())); // house spawn is walkable
        assert!(map.is_walkable(1, 0, &BTreeSet::new())); // path
        assert!(map.is_walkable(2, 0, &BTreeSet::new())); // stage
    }

    #[test]
    fn stages_can_be_declared_by_char() {
        const MAP: &str = r#"
[legend]
. = ow:grass
a = ow:path group=after_level1
1 = ow:stage id=level1 level=assets/levels/level1.txt name=1
2 = ow:stage id=level2 level=assets/levels/level2.txt name=2

[path_groups]
after_level1: locked=true unlock_on_cleared=level1

[map]
1a2
"#;
        let map = OverworldMap::parse(MAP).unwrap();
        assert_eq!(map.stages.len(), 2);
        assert_eq!(map.stages[0].id, "level1");
        assert_eq!(map.stages[0].tile, (0, 0));
        assert_eq!(map.stages[1].id, "level2");
        assert_eq!(map.stages[1].tile, (2, 0));
    }

    #[test]
    fn legend_chars_can_define_path_groups() {
        const MAP: &str = r#"
[legend]
. = ow:grass
p = ow:path
a = ow:path group=after_level1
S = ow:stage

[stages]
0,0: id=level1 level=assets/levels/level1.txt name=1
2,0: id=level2 level=assets/levels/level2.txt name=2

[path_groups]
after_level1: locked=true unlock_on_cleared=level1

[map]
SaS
"#;
        let map = OverworldMap::parse(MAP).unwrap();
        let mut cleared = BTreeSet::new();
        assert!(!map.is_walkable(1, 0, &cleared));
        cleared.insert("level1".to_owned());
        assert!(map.is_walkable(1, 0, &cleared));
    }

    #[test]
    fn path_groups_unlock_when_level_is_cleared() {
        const MAP: &str = r#"
[legend]
. = ow:grass
p = ow:path
S = ow:stage

[stages]
0,0: id=level1 level=assets/levels/level1.txt name=1
2,0: id=level2 level=assets/levels/level2.txt name=2

[path_groups]
start: locked=false
after_level1: locked=true unlock_on_cleared=level1

[paths]
1,0: group=after_level1

[map]
SpS
"#;
        let map = OverworldMap::parse(MAP).unwrap();
        let mut cleared = BTreeSet::new();
        assert!(map.is_walkable(0, 0, &cleared)); // stage 1 (start)
        assert!(!map.is_walkable(1, 0, &cleared)); // locked path
        cleared.insert("level1".to_owned());
        assert!(map.is_walkable(1, 0, &cleared)); // unlocked by event (level cleared)
        assert!(map.is_walkable(2, 0, &cleared)); // next stage reachable after clear
    }
}
