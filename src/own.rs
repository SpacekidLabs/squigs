//! Your own modules: frames saved by name. Each is a sketch holding one closed frame, so
//! it needs no format of its own. Using one copies it into the sketch; the library is not
//! needed to open that sketch again, and changing it later changes nothing there.
use crate::{
    model::{Drawing, Endpoint, Id, Project},
    parser, project,
};
use std::path::{Path, PathBuf};

const LONGEST: usize = 40;

/// The name a box's words ask for, as it is kept: the first line, in capitals.
pub fn name_of(text: &str) -> String {
    text.lines().next().unwrap_or("").trim().to_uppercase()
}
/// Why a module can't have this name.
pub fn refuse(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("Give the frame a name first.".into());
    }
    if name.chars().count() > LONGEST
        || name.starts_with(' ')
        || !name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || " -_".contains(c))
    {
        return Some("Use up to 40 letters, digits, spaces, - and _.".into());
    }
    if let Some(m) = parser::parse(name) {
        return Some(format!(
            "{name} is a built-in module ({}). Choose another name.",
            m.kind.name()
        ));
    }
    None
}
fn path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.{}", project::EXTENSION))
}
pub fn exists(dir: &Path, name: &str) -> bool {
    refuse(name).is_none() && path(dir, name).is_file()
}
pub fn list(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| project::is_sketch(path))
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .filter(|name| refuse(name).is_none())
        .collect();
    names.sort();
    names
}

/// The frame with its contents and ports, closed, as a sketch of its own.
pub fn extract(project: &Project, frame: Id) -> Result<Project, String> {
    let mut p = project.clone();
    let Some(e) = p.element(frame).filter(|e| e.group.is_some()) else {
        return Err("Select a frame first.".into());
    };
    let Drawing::Rectangle { text, .. } = &e.drawing else {
        return Err("Select a frame first.".into());
    };
    let name = name_of(text);
    if let Some(reason) = refuse(&name) {
        return Err(reason);
    }
    if e.is_collapsed() {
        let ports = p.ports(frame);
        p.element_mut(frame).unwrap().group.as_mut().unwrap().ports = ports;
    } else {
        p.toggle_frame(frame);
    }
    let group = p.element(frame).unwrap().group.clone().unwrap();
    if group.ports.is_empty() {
        return Err("Connect something across the frame's edge first: those are its ports.".into());
    }
    let inside = |id: Option<Id>| id.is_some_and(|id| group.members.contains(&id));
    p.elements.retain(|e| {
        e.id == frame
            || group.members.contains(&e.id)
            || matches!(&e.drawing, Drawing::Arrow { from, to }
                if inside(from.attached) && inside(to.attached))
    });
    for e in &mut p.elements {
        // A knob belongs to the sketch it was assigned in.
        e.midi = None;
        if e.id == frame {
            if let Drawing::Rectangle { text, .. } = &mut e.drawing {
                *text = name.clone();
            }
        }
    }
    p.title = name;
    Ok(p)
}
pub fn save(dir: &Path, module: &Project) -> Result<(), String> {
    root(module).ok_or("This holds no module.")?;
    if let Some(reason) = refuse(&module.title) {
        return Err(reason);
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    project::save(&path(dir, &module.title), module)
}
pub fn load(dir: &Path, name: &str) -> Result<Project, String> {
    if let Some(reason) = refuse(name) {
        return Err(reason);
    }
    let mut module = project::load(&path(dir, name))?;
    let frame = root(&module).ok_or("This file holds no module.")?;
    // Whatever the file is called is the module's name.
    if let Drawing::Rectangle { text, .. } = &mut module.element_mut(frame).unwrap().drawing {
        *text = name.into();
    }
    Ok(module)
}
/// The closed frame that holds everything else.
fn root(module: &Project) -> Option<Id> {
    let frame = module.elements.iter().find(|e| {
        e.is_collapsed()
            && module.elements.iter().all(|other| {
                !other
                    .group
                    .as_ref()
                    .is_some_and(|g| g.members.contains(&e.id))
            })
    })?;
    let members = &frame.group.as_ref()?.members;
    let contained = |id: Option<Id>| id.is_some_and(|id| members.contains(&id));
    module
        .elements
        .iter()
        .all(|e| {
            e.id == frame.id
                || members.contains(&e.id)
                || matches!(&e.drawing, Drawing::Arrow { from, to }
                    if contained(from.attached) && contained(to.attached))
        })
        .then_some(frame.id)
}

impl Project {
    /// Puts a copy of a module here. Returns its frame.
    pub fn add_module(&mut self, module: Project, position: [f32; 2]) -> Option<Id> {
        let frame = root(&module)?;
        let Drawing::Rectangle { position: from, .. } = module.element(frame)?.drawing else {
            return None;
        };
        let index = module.elements.iter().position(|e| e.id == frame)?;
        let delta = [position[0] - from[0], position[1] - from[1]];
        Some(self.merge(module, delta)[index])
    }
    /// The box with the module's name becomes the module. Its cables go to the first
    /// input and come from the first output.
    pub fn become_module(&mut self, id: Id, module: Project) -> Option<Id> {
        let Drawing::Rectangle { position, .. } = self.element(id)?.drawing else {
            return None;
        };
        let frame = self.add_module(module, position)?;
        self.elements.retain(|e| e.id != id);
        let ports = self.ports(frame);
        let input = ports.iter().find(|p| !p.is_output()).copied();
        let output = ports.iter().find(|p| p.is_output()).copied();
        let mut wires = vec![];
        for e in &mut self.elements {
            let Drawing::Arrow { from, to } = &mut e.drawing else {
                continue;
            };
            use crate::frames::Side;
            let attach = |end: &mut Endpoint, port: Option<crate::frames::Port>| {
                end.attached = port.map(|p| p.id);
                match port.map(|p| p.side) {
                    Some(Side::Output(output)) => end.output = output,
                    Some(Side::Parameter(param)) => end.parameter = Some(param),
                    _ => end.parameter = None,
                }
            };
            let mut touched = false;
            if from.attached == Some(id) {
                attach(from, output);
                touched = true;
            }
            if to.attached == Some(id) {
                attach(to, input);
                touched = true;
            }
            if touched && from.attached.is_some() && to.attached.is_some() {
                wires.push(e.id);
            }
        }
        for wire in wires {
            crate::graph::interpret_new_connection(self, wire);
        }
        Some(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        audio::Engine,
        graph::Graph,
        parser::Param,
        recipes::{assemble, audio, control},
    };

    pub(crate) fn kick_sketch() -> (Project, Id) {
        let mut p = assemble(
            &[
                ("CLOCK\nBPM 240", 0.0, 0.0),
                ("KICK\nFREQ 60", 2.0, 0.0),
                ("GAIN", 3.0, 0.0),
                ("OUT", 5.0, 0.0),
                ("LFO\n3 Hz", 0.0, 2.0),
            ],
            &[
                audio(0, 1),
                audio(1, 2),
                audio(2, 3),
                control(4, 1, Param::Decay, 0.2),
            ],
        );
        let frame = p.frame_around(&[2, 3].into(), "MyKick").unwrap();
        (p, frame)
    }
    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("squigs-own-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }
    fn sound(p: &Project) -> Vec<[f32; 2]> {
        let graph = Graph::from_project(p);
        assert!(graph.warnings.is_empty(), "{:?}", graph.warnings);
        let mut e = Engine::new(&graph, 48_000.0);
        (0..48_000).map(|_| e.sample_stereo(true, false)).collect()
    }

    #[test]
    fn names_that_clash_or_make_no_file_are_refused() {
        for name in crate::catalog::MODULES.iter().flat_map(|m| {
            std::iter::once(m.code)
                .chain(m.aliases.split(','))
                .map(str::trim)
                .filter(|a| *a != "—")
        }) {
            assert!(refuse(&name_of(name)).is_some(), "{name}");
        }
        for name in ["", "../X", "A/B", "A.B", "É", " A", &"A".repeat(41)] {
            assert!(refuse(name).is_some(), "{name}");
        }
        for name in ["MYKICK", "MY KICK 2", "BD-808_A"] {
            assert!(refuse(name).is_none(), "{name}");
        }
        let (mut p, frame) = kick_sketch();
        if let Drawing::Rectangle { text, .. } = &mut p.element_mut(frame).unwrap().drawing {
            *text = "kick".into();
        }
        let error = extract(&p, frame).unwrap_err();
        assert!(error.contains("built-in"), "{error}");
    }

    #[test]
    fn a_saved_module_becomes_part_of_another_sketch_by_name() {
        let dir = dir("use");
        let (p, frame) = kick_sketch();
        let before = p.clone();
        save(&dir, &extract(&p, frame).unwrap()).unwrap();
        assert_eq!(p, before);
        assert_eq!(list(&dir), ["MYKICK"]);
        assert!(exists(&dir, &name_of("mykick\nwhatever")));
        // CLOCK → box → OUT in a new sketch.
        let mut q = assemble(
            &[
                ("CLOCK\nBPM 240", 0.0, 0.0),
                ("mykick", 2.0, 0.0),
                ("OUT", 3.0, 0.0),
            ],
            &[audio(0, 1), audio(1, 2)],
        );
        assert!(Graph::from_project(&q).edges.is_empty());
        let placed = q.become_module(2, load(&dir, "MYKICK").unwrap()).unwrap();
        assert!(q.element(2).is_none());
        assert!(q.element(placed).unwrap().is_collapsed());
        let heard = sound(&q);
        assert!(heard.iter().any(|x| x[0].abs() > 0.05));
        // All its ports came along, also the one nothing is connected to.
        assert_eq!(q.ports(placed).len(), 3);
        // Nested once more, and used twice.
        let again = q.add_module(load(&dir, "MYKICK").unwrap(), [900.0, 0.0]);
        assert_ne!(again, Some(placed));
        // Without the library it loads and sounds the same.
        let text = serde_json::to_string(&q).unwrap();
        let (mut changed, frame) = kick_sketch();
        Param::Frequency.write(changed.element_mut(2).unwrap().text_mut().unwrap(), 300.0);
        save(&dir, &extract(&changed, frame).unwrap()).unwrap();
        assert_eq!(sound(&q), heard, "the library changed, the sketch not");
        std::fs::remove_dir_all(&dir).unwrap();
        let loaded = project::decode(&text).unwrap();
        assert_eq!(loaded, q);
        assert_eq!(sound(&loaded), heard);
    }

    #[test]
    fn a_frame_without_ports_and_files_without_a_module_are_refused() {
        let dir = dir("bad");
        let mut p = assemble(&[("KICK", 0.0, 0.0)], &[]);
        let frame = p.frame_around(&[1].into(), "ALONE").unwrap();
        assert!(extract(&p, frame).unwrap_err().contains("ports"));
        assert!(extract(&p, 1).is_err());
        std::fs::create_dir_all(&dir).unwrap();
        // Any sketch that someone put there, and something that is none.
        project::save(&dir.join("SKETCH.squigs"), &p).unwrap();
        std::fs::write(dir.join("JUNK.squigs"), "junk").unwrap();
        std::fs::write(dir.join("KICK.squigs"), "junk").unwrap();
        assert_eq!(list(&dir), ["JUNK", "SKETCH"]);
        assert!(load(&dir, "SKETCH").is_err());
        assert!(load(&dir, "JUNK").is_err());
        assert!(load(&dir, "NOT THERE").is_err());
        assert!(!exists(&dir, "KICK"));
        assert!(list(&dir.join("nowhere")).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
