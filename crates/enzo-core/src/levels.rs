//! Níveis embutidos no binário (sem IO no core).

pub const LEVEL_1: &str = include_str!("../../../assets/levels/level1.txt");
pub const LEVEL_2: &str = include_str!("../../../assets/levels/level2.txt");
pub const LEVEL_3: &str = include_str!("../../../assets/levels/level3.txt");
pub const LEVEL_4: &str = include_str!("../../../assets/levels/level4.txt");
pub const LEVEL_5: &str = include_str!("../../../assets/levels/level5.txt");
pub const LEVEL_6: &str = include_str!("../../../assets/levels/level6.txt");
pub const LEVEL_7: &str = include_str!("../../../assets/levels/level7.txt");
pub const LEVEL_8: &str = include_str!("../../../assets/levels/level8.txt");
pub const SANDBOX_LEVEL: &str = include_str!("../../../assets/levels/sandbox_flat.txt");

pub fn level_by_source(source: &str) -> Option<&'static str> {
    match source.trim() {
        "assets/levels/level1.txt" | "level1" | "LEVEL_1" => Some(LEVEL_1),
        "assets/levels/level2.txt" | "level2" | "LEVEL_2" => Some(LEVEL_2),
        "assets/levels/level3.txt" | "level3" | "LEVEL_3" => Some(LEVEL_3),
        "assets/levels/level4.txt" | "level4" | "LEVEL_4" => Some(LEVEL_4),
        "assets/levels/level5.txt" | "level5" | "LEVEL_5" => Some(LEVEL_5),
        "assets/levels/level6.txt" | "level6" | "LEVEL_6" => Some(LEVEL_6),
        "assets/levels/level7.txt" | "level7" | "LEVEL_7" => Some(LEVEL_7),
        "assets/levels/level8.txt" | "level8" | "LEVEL_8" => Some(LEVEL_8),
        _ => None,
    }
}
