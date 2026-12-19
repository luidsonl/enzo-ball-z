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
    pub unlock_requires: Vec<String>,
}

impl OverworldStageDef {
    pub fn is_unlocked_by(&self, cleared: &std::collections::BTreeSet<String>) -> bool {
        self.unlock_requires.iter().all(|r| cleared.contains(r))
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
    pub metadata: OverworldMetadata,
    pub stages: Vec<OverworldStageDef>,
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
        for def in super::tile::TILE_DEFS {
            if let Some(sym) = def.symbol {
                legend.insert(sym, def.id);
            }
        }
        let mut stages: Vec<OverworldStageDef> = Vec::new();
        let mut grid_lines: Vec<String> = Vec::new();
        let mut section = "metadata";
        let mut start: Option<(usize, usize)> = None;

        for raw in trimmed.lines() {
            let t = raw.trim();
            if t.is_empty() {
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
                        let id = parse_tile_value(val.trim())?;
                        legend.insert(sym, id);
                    }
                }
                "stages" => {
                    stages.push(parse_stage_line(t)?);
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
            }
        }

        // validate/normalize stages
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
        // stage tile markers should exist in map; allow stage tile without metadata? no.
        for stage in &stages {
            let idx = stage.tile.1 * width + stage.tile.0;
            if tiles[idx] != OverworldTileId::Stage {
                return Err(OverworldError::InvalidStageLine(format!(
                    "stage '{}' not on stage tile",
                    stage.id
                )));
            }
        }

        let start = start
            .or_else(|| stages.first().map(|s| s.tile))
            .ok_or(OverworldError::MissingStart)?;
        if start.0 >= width || start.1 >= height {
            return Err(OverworldError::MissingStart);
        }

        Ok(Self {
            width,
            height,
            tiles,
            metadata,
            stages,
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
    pub fn is_walkable(
        &self,
        x: usize,
        y: usize,
        cleared: &std::collections::BTreeSet<String>,
    ) -> bool {
        let def = self.def_at(x, y);
        if def.walkable {
            if def.id == OverworldTileId::Stage {
                if let Some(stage) = self.stage_at(x, y) {
                    return stage.is_unlocked_by(cleared) || cleared.contains(&stage.id);
                }
                return false;
            }
            return true;
        }
        false
    }
}

fn parse_tile_value(value: &str) -> Result<OverworldTileId, OverworldError> {
    let v = value.trim();
    let v = v.strip_prefix("ow:").unwrap_or(v);
    def_by_name(v)
        .map(|d| d.id)
        .ok_or_else(|| OverworldError::UnknownLegendValue(v.to_owned()))
}

fn parse_coord(s: &str) -> Option<(usize, usize)> {
    let (a, b) = s.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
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
    let mut unlock_requires: Vec<String> = Vec::new();
    for part in rest.trim().split_whitespace() {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        match k.trim().to_ascii_lowercase().as_str() {
            "id" => id = v.trim().to_owned(),
            "level" => level = v.trim().to_owned(),
            "name" | "label" => name = v.trim().to_owned(),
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
    fn cleared_node_is_passable() {
        let map = OverworldMap::parse(MAP).unwrap();
        let mut cleared = BTreeSet::new();
        // stage 2 locked initially
        assert!(!map.is_walkable(3, 1, &cleared));
        cleared.insert("level1".to_owned());
        assert!(map.is_walkable(3, 1, &cleared));
        // cleared node itself is passable
        cleared.insert("level2".to_owned());
        assert!(map.is_walkable(3, 1, &cleared));
    }
}
