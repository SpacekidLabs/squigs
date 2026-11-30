use crate::model::{Drawing, Project};
use std::{collections::HashSet, path::Path};

pub const MAX_FILE_BYTES: u64 = 384 * 1024 * 1024;

/// File extension for sketches.
pub const EXTENSION: &str = "squigs";
/// Extension used before the rename to Squigs. Still opened; never written.
pub const LEGACY_EXTENSION: &str = "exaclibre";
/// Every extension the Open dialog accepts.
pub const OPEN_EXTENSIONS: [&str; 3] = [EXTENSION, LEGACY_EXTENSION, "json"];

/// True for `.squigs` and legacy `.exaclibre` sketch files (not plain `.json`, which may be anything).
pub fn is_sketch(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        e.eq_ignore_ascii_case(EXTENSION) || e.eq_ignore_ascii_case(LEGACY_EXTENSION)
    })
}

/// True for a legacy `.exaclibre` path, which is saved under a new `.squigs` name instead.
pub fn is_legacy(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(LEGACY_EXTENSION))
}

pub fn decode(source: &str) -> Result<Project, String> {
    if source.len() as u64 > MAX_FILE_BYTES {
        return Err("Project exceeds 384 MB.".into());
    }
    let mut p: Project =
        serde_json::from_str(source).map_err(|e| format!("Invalid project: {e}"))?;
    if p.version != 2 {
        return Err(format!(
            "Unsupported project version {}. This build uses named-port projects (version 2).",
            p.version
        ));
    }
    if p.elements.len() > 10000 {
        return Err("Project exceeds 10,000 drawings.".into());
    }
    let mut ids = HashSet::new();
    let valid_point = |v: &[f32; 2]| v.iter().all(|x| x.is_finite() && x.abs() <= 1e7);
    for e in &p.elements {
        if e.id == 0 || e.id >= p.next_id || !ids.insert(e.id) || p.next_id == u64::MAX {
            return Err("Invalid or duplicate drawing IDs.".into());
        }
        if !e.amount.is_finite()
            || !e.offset.is_finite()
            || !e.bend.is_finite()
            || e.bend.abs() > 10000.0
            || !e.font_size.is_finite()
            || !(8.0..=96.0).contains(&e.font_size)
        {
            return Err("Invalid drawing style or feedback amount.".into());
        }
        if e.parameter_offsets.len() > crate::parser::PARAMS
            || e.parameter_offsets
                .iter()
                .any(|(_, point)| !valid_point(point))
            || e.exposed
                .as_ref()
                .is_some_and(|p| p.len() > crate::parser::PARAMS)
            || e.expanded_size
                .is_some_and(|p| !valid_point(&p) || p.iter().any(|v| *v < 1.0))
        {
            return Err("Invalid parameter presentation".into());
        }
        if e.asset.is_some() && !matches!(e.drawing, Drawing::Rectangle { .. }) {
            return Err("Assets must belong to boxes".into());
        }
        if e.group.as_ref().is_some_and(|g| {
            !matches!(e.drawing, Drawing::Rectangle { .. })
                || g.members.len() > 10000
                || g.ports.len() > 1000
                || g.open_size
                    .is_some_and(|p| !valid_point(&p) || p.iter().any(|v| *v < 1.0))
        }) {
            return Err("Invalid frame".into());
        }
        if e.line.as_ref().is_some_and(|l| l.text.len() > 10000) {
            return Err("Line settings exceed 10,000 bytes".into());
        }
        if e.text_input.as_ref().is_some_and(|v| v.len() > 10000) {
            return Err("Text input exceeds 10,000 bytes".into());
        }
        let valid = match &e.drawing {
            Drawing::Rectangle {
                position,
                size,
                text,
            } => {
                valid_point(position)
                    && valid_point(size)
                    && size.iter().all(|v| *v >= 1.0)
                    && text.len() <= 10000
            }
            Drawing::Text { position, text } => valid_point(position) && text.len() <= 10000,
            Drawing::Arrow { from, to } => valid_point(&from.position) && valid_point(&to.position),
            Drawing::Line { from, to } => valid_point(from) && valid_point(to),
            Drawing::Freehand { points } => points.len() <= 50000 && points.iter().all(valid_point),
        };
        if !valid {
            return Err("Project contains invalid geometry or oversized text.".into());
        }
    }
    for e in &mut p.elements {
        if let Some(asset) = &mut e.asset {
            asset.prepare();
        }
    }
    Ok(p)
}

pub fn load(path: &Path) -> Result<Project, String> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = String::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut bytes)
        .map_err(|e| e.to_string())?;
    decode(&bytes)
}

pub fn save(path: &Path, p: &Project) -> Result<(), String> {
    let bytes = serde_json::to_string_pretty(p).map_err(|e| e.to_string())?;
    // Validate our own output, then atomically replace the destination on the same filesystem.
    decode(&bytes)?;
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = std::path::PathBuf::from(temp);
    std::fs::write(&temp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&temp, path).map_err(|e| e.to_string())
}

#[derive(Default)]
pub struct History {
    undo: Vec<Project>,
    redo: Vec<Project>,
}
impl History {
    pub fn record(&mut self, before: Project, after: &Project) {
        if before == *after {
            return;
        }
        if self.undo.last() != Some(&before) {
            self.undo.push(before);
        }
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    pub fn undo(&mut self, current: &mut Project) {
        if let Some(previous) = self.undo.pop() {
            self.redo.push(std::mem::replace(current, previous));
        }
    }
    pub fn redo(&mut self, current: &mut Project) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(current, next));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sketch_extensions() {
        assert!(is_sketch(Path::new("a/b.squigs")));
        assert!(is_sketch(Path::new("old.EXACLIBRE")));
        assert!(!is_sketch(Path::new("notes.json")));
        assert!(!is_sketch(Path::new("kick.wav")));
        assert!(is_legacy(Path::new("my-sketch.exaclibre")));
        assert!(!is_legacy(Path::new("my-sketch.squigs")));
    }
    #[test]
    fn legacy_exaclibre_files_still_open() {
        let dir = std::env::temp_dir().join(format!("squigs-legacy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = dir.join("my-sketch.exaclibre");
        save(&old, &Project::default()).unwrap();
        assert_eq!(load(&old).unwrap(), Project::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn roundtrip_and_history_restore_graph() {
        let mut p = Project::default();
        assert_eq!(decode(&serde_json::to_string(&p).unwrap()).unwrap(), p);
        let original = p.clone();
        let mut h = History::default();
        p.elements[2].text_mut().unwrap().replace_range(.., "NOISE");
        let edited = p.clone();
        h.record(original.clone(), &p);
        h.undo(&mut p);
        assert_eq!(p, original);
        h.redo(&mut p);
        assert_eq!(p, edited);
    }
    #[test]
    fn invalid_ids_are_rejected() {
        let mut p = Project::default();
        p.elements[1].id = p.elements[0].id;
        assert!(decode(&serde_json::to_string(&p).unwrap()).is_err());
    }
}
