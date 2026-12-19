//! Overworld persistent state (cleared stages/cursor).

use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OverworldSaveData {
    pub version: u16,
    pub current_map: String,
    pub cursor_col: u16,
    pub cursor_row: u16,
    pub cleared_stages: Vec<String>,
    pub last_stage: Option<String>,
}

pub const OVERWORLD_SAVE_VERSION: u16 = 1;

impl Default for OverworldSaveData {
    fn default() -> Self {
        Self {
            version: OVERWORLD_SAVE_VERSION,
            current_map: "world1".to_owned(),
            cursor_col: 0,
            cursor_row: 0,
            cleared_stages: Vec::new(),
            last_stage: None,
        }
    }
}

impl OverworldSaveData {
    pub fn migrate(mut self) -> Option<Self> {
        if self.version != OVERWORLD_SAVE_VERSION {
            return None;
        }
        self.sanitize();
        Some(self)
    }

    pub fn sanitize(&mut self) {
        if self.current_map.trim().is_empty() {
            self.current_map = "world1".to_owned();
        }
        let mut set = BTreeSet::new();
        for id in self.cleared_stages.drain(..) {
            let id = id.trim();
            if !id.is_empty() {
                set.insert(id.to_owned());
            }
        }
        self.cleared_stages = set.into_iter().collect();
        if let Some(last) = &self.last_stage {
            if last.trim().is_empty() {
                self.last_stage = None;
            }
        }
    }

    pub fn is_cleared(&self, stage_id: &str) -> bool {
        self.cleared_stages.iter().any(|s| s == stage_id)
    }

    pub fn mark_cleared(&mut self, stage_id: &str) {
        if stage_id.trim().is_empty() {
            return;
        }
        if !self.is_cleared(stage_id) {
            self.cleared_stages.push(stage_id.to_owned());
            self.cleared_stages.sort();
            self.cleared_stages.dedup();
        }
        self.last_stage = Some(stage_id.to_owned());
    }
}
