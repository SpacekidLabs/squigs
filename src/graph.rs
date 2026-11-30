use crate::{
    model::{Drawing, Id, Mapping, Project, Timing},
    parser::{Module, Param},
};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: Id,
    pub module: Module,
    /// Which copy of a poly voice it belongs to.
    pub copy: Option<usize>,
    /// It has a left and a right side.
    pub stereo: bool,
    /// For what hands out notes: where they come from, and to how many copies.
    pub notes: Option<(usize, usize)>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub id: Id,
    pub from: usize,
    pub output: crate::parser::Output,
    pub to: usize,
    pub parameter: Option<Param>,
    pub feedback: bool,
    pub gain: f32,
    pub offset: f32,
    pub mapping: Mapping,
    pub conversion: crate::media::Conversion,
    /// It leaves this copy of a poly voice.
    pub copy: Option<usize>,
    /// It carries both sides. Until the graph is complete: it would.
    pub stereo: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub order: Vec<usize>,
    pub warnings: Vec<String>,
    /// Copies of poly voices, those of a frame next to each other.
    pub copies: Vec<crate::poly::CopyOf>,
}
impl Graph {
    pub fn prepare_speech(&mut self) -> Result<(), String> {
        for node in &mut self.nodes {
            if node.module.kind == crate::parser::Kind::Tts && !node.module.speech.is_empty() {
                node.module.speech_pcm = Some(crate::speech::synthesize(&node.module.speech)?);
            }
        }
        Ok(())
    }
    pub fn from_project(project: &Project) -> Self {
        let mut g = Self::default();
        for e in &project.elements {
            if matches!(e.drawing, Drawing::Text{..}) && !project.elements.iter().any(|wire|matches!(&wire.drawing,Drawing::Arrow{from,..} if from.attached==Some(e.id))) {continue;}
            if let Some(module) = e.module() {
                g.nodes.push(Node {
                    id: e.id,
                    module,
                    copy: None,
                    stereo: false,
                    notes: None,
                });
            }
        }
        let ids: HashMap<_, _> = g.nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let mut drawn_waves = vec![];
        let mut spoken_sources = std::collections::HashSet::new();
        // Explicit delays are installed first. Prefer immediate edges when choosing
        // automatic causal boundaries; drawing positions never affect execution.
        for timing in [Timing::Delayed, Timing::Immediate, Timing::Auto] {
            for e in project.elements.iter().filter(|e| e.timing == timing) {
                let Drawing::Arrow { from, to } = &e.drawing else {
                    continue;
                };
                let Some((&a, &b)) = from
                    .attached
                    .and_then(|id| ids.get(&id))
                    .zip(to.attached.and_then(|id| ids.get(&id)))
                else {
                    continue;
                };
                let kind = g.nodes[b].module.kind;
                if e.conversion == crate::media::Conversion::Media {
                    let source = &g.nodes[a].module;
                    let valid_source = crate::live_media::is_live(source.kind)
                        || source.data.as_ref().is_some_and(|d| {
                            matches!(
                                d.data_type(),
                                crate::media::DataType::Image | crate::media::DataType::Text
                            )
                        });
                    if !crate::live_media::is_live(kind)
                        || to.parameter.is_some()
                        || from.output != crate::parser::Output::Main
                        || !valid_source
                    {
                        g.warnings.push(format!("Cable {}: whole media needs an image/text main output and a PICTURE or TEXT FX body.", e.id));
                        continue;
                    }
                    if g.edges.iter().any(|edge| {
                        edge.to == b && edge.conversion == crate::media::Conversion::Media
                    }) {
                        g.warnings.push(format!("Cable {}: one whole-media input per live module; use Feedback to blend its previous result.", e.id));
                        continue;
                    }
                }
                if e.conversion == crate::media::Conversion::Speech {
                    if crate::live_media::is_live(g.nodes[a].module.kind) {
                        g.warnings.push(format!("Cable {}: live text is numeric at audio rate; use the vowel input. Full local speech uses static text.", e.id));
                        continue;
                    }

                    if kind != crate::parser::Kind::Tts
                        || to.parameter.is_some()
                        || from.output != crate::parser::Output::Main
                    {
                        g.warnings.push(format!(
                            "Cable {}: text speech needs a text main output and a TTS body input.",
                            e.id
                        ));
                        continue;
                    }
                    let text = g.nodes[a]
                        .module
                        .data
                        .as_ref()
                        .and_then(|d| d.text())
                        .map(str::to_owned);
                    if let Some(text) = text {
                        if spoken_sources.insert(b) {
                            g.nodes[b].module.speech = "".into();
                        }
                        let old = &g.nodes[b].module.speech;
                        g.nodes[b].module.speech = if old.is_empty() {
                            text
                        } else {
                            format!("{old} {text}")
                        }
                        .into();
                    } else {
                        g.warnings.push(format!("Cable {}: select a numeric conversion for this source, or connect text.", e.id));
                        continue;
                    }
                }
                if !g.nodes[a].module.outputs().contains(&from.output) {
                    g.warnings
                        .push(format!("Cable {}: source output is unavailable.", e.id));
                    continue;
                }
                if from.parameter.is_some() {
                    g.warnings.push(format!(
                        "Cable {}: start at a module output, not a parameter input.",
                        e.id
                    ));
                    continue;
                }
                if kind == crate::parser::Kind::Wavetable && to.parameter.is_none() {
                    let source = project
                        .elements
                        .iter()
                        .find(|s| Some(s.id) == from.attached);
                    if let Some(Drawing::Freehand { points }) = source.map(|s| &s.drawing) {
                        // The drawing itself goes in, not what it plays.
                        if let Some(stroke) = crate::drawn::Stroke::new(points) {
                            let left = points.iter().map(|p| p[0]).fold(f32::MAX, f32::min);
                            drawn_waves.push((b, left, stroke));
                        }
                        continue;
                    }
                }
                if let Some(param) = to.parameter {
                    if !kind.parameters().contains(&param) {
                        g.warnings.push(format!(
                            "Cable {}: {} has no {} input.",
                            e.id,
                            kind.name(),
                            param.label()
                        ));
                        continue;
                    }
                } else if !kind.has_input() {
                    g.warnings.push(format!(
                        "Cable {}: {} has no body input. Connect to a blue parameter box.",
                        e.id,
                        kind.name()
                    ));
                    continue;
                }
                if e.mapping == Mapping::Octaves
                    && !matches!(to.parameter, Some(Param::Frequency | Param::Cutoff))
                {
                    g.warnings.push(format!(
                        "Cable {}: octave mapping requires Frequency or Cutoff.",
                        e.id
                    ));
                    continue;
                }
                let feedback = e.conversion == crate::media::Conversion::Media
                    || timing == Timing::Delayed
                    || a == b
                    || g.reachable(b, a);
                if timing == Timing::Immediate
                    && feedback
                    && e.conversion != crate::media::Conversion::Media
                {
                    g.warnings.push(format!("Cable {}: this cycle still needs a one-sample delay. Set another cable to Delayed to move it.", e.id));
                }
                g.edges.push(Edge {
                    id: e.id,
                    from: a,
                    output: from.output,
                    to: b,
                    parameter: to.parameter,
                    feedback,
                    gain: e.amount,
                    offset: e.offset,
                    mapping: e.mapping,
                    conversion: e.conversion,
                    copy: None,
                    stereo: e.stereo,
                });
            }
        }
        // From left to right, as they lie on the canvas.
        drawn_waves.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (node, _, stroke) in drawn_waves {
            std::sync::Arc::make_mut(&mut g.nodes[node].module.waves).push(stroke);
        }
        crate::poly::expand(project, &mut g);
        crate::stereo::spread(&mut g);
        let mut degree = vec![0usize; g.nodes.len()];
        for e in g.edges.iter().filter(|e| !e.feedback) {
            degree[e.to] += 1;
        }
        let mut ready: Vec<_> = degree
            .iter()
            .enumerate()
            .filter(|(_, d)| **d == 0)
            .map(|(i, _)| i)
            .collect();
        while let Some(i) = ready.pop() {
            g.order.push(i);
            for e in g.edges.iter().filter(|e| e.from == i && !e.feedback) {
                degree[e.to] -= 1;
                if degree[e.to] == 0 {
                    ready.push(e.to);
                }
            }
        }
        g
    }
    fn reachable(&self, from: usize, to: usize) -> bool {
        let mut visited = vec![false; self.nodes.len()];
        let mut stack = vec![from];
        while let Some(i) = stack.pop() {
            if i == to {
                return true;
            }
            if visited[i] {
                continue;
            }
            visited[i] = true;
            stack.extend(
                self.edges
                    .iter()
                    .filter(|e| e.from == i && !e.feedback)
                    .map(|e| e.to),
            );
        }
        false
    }
}

/// Materialize a visible interpretation only for newly created/repatched cables.
/// Existing project routing is never silently changed on load.
pub fn interpret_new_connection(project: &mut Project, wire: Id) {
    use crate::{
        media::{Conversion, DataType},
        parser::{Kind, Output},
    };
    if let Some(e) = project.element_mut(wire) {
        e.stereo = matches!(e.drawing, Drawing::Arrow { .. });
    }
    if let Some(param) = crate::lines::landing(project, wire) {
        if let Some(e) = project.element_mut(wire) {
            e.amount = 1.0;
            e.offset = 0.0;
            e.mapping = if param == Param::Frequency {
                Mapping::Replace
            } else {
                Mapping::Linear
            };
            if let Drawing::Arrow { to, .. } = &mut e.drawing {
                to.parameter = Some(param);
            }
        }
    }
    project.update_lines();
    let Some(e) = project.element(wire) else {
        return;
    };
    let Drawing::Arrow { from, to } = &e.drawing else {
        return;
    };
    let Some(source) = from
        .attached
        .and_then(|id| project.element(id))
        .and_then(|e| e.module())
    else {
        return;
    };
    let Some(target) = to
        .attached
        .and_then(|id| project.element(id))
        .and_then(|e| e.module())
    else {
        return;
    };
    let target_id = to.attached.unwrap();
    let mut parameter = to.parameter;
    let mut conversion = Conversion::Direct;
    let mut amount = e.amount;
    let mut offset = e.offset;
    let mut mapping = e.mapping;
    if parameter.is_none() {
        if crate::live_media::is_live(target.kind) {
            if from.output == Output::Main
                && (crate::live_media::is_live(source.kind)
                    || source
                        .data
                        .as_ref()
                        .is_some_and(|d| matches!(d.data_type(), DataType::Image | DataType::Text)))
            {
                conversion = Conversion::Media;
                amount = 1.0;
                offset = 0.0;
                mapping = Mapping::Linear;
            } else {
                parameter = Some(if target.kind == Kind::Picture {
                    Param::Brightness
                } else {
                    Param::CharShift
                });
                amount = if target.kind == Kind::Picture {
                    0.5
                } else {
                    12.0
                };
                mapping = Mapping::Linear;
            }
        } else if target.kind == Kind::Tts {
            if from.output == Output::Main
                && !crate::live_media::is_live(source.kind)
                && source
                    .data
                    .as_ref()
                    .is_some_and(|d| d.data_type() == DataType::Text)
            {
                conversion = Conversion::Speech;
            } else {
                parameter = Some(Param::Phoneme);
                conversion = Conversion::Phoneme;
                amount = 1.0;
                mapping = Mapping::Replace;
            }
        } else if matches!(
            target.kind,
            Kind::AudioFile
                | Kind::Sampler
                | Kind::Granular
                | Kind::ImageFile
                | Kind::TextFile
                | Kind::ByteFile
        ) {
            parameter = Some(
                if matches!(
                    target.kind,
                    Kind::AudioFile | Kind::Sampler | Kind::Granular
                ) && matches!(
                    source.kind,
                    Kind::Clock
                        | Kind::Steps
                        | Kind::Keyboard
                        | Kind::PianoRoll
                        | Kind::Divider
                        | Kind::Multiplier
                        | Kind::GateLength
                        | Kind::Adsr
                        | Kind::Compare
                ) {
                    Param::Trigger
                } else {
                    Param::Position
                },
            );
            amount = 1.0;
            mapping = Mapping::Replace;
        } else if target.kind == Kind::Wavetable
            && project
                .element(from.attached.unwrap())
                .is_some_and(|e| matches!(e.drawing, Drawing::Freehand { .. }))
        {
            // A line drawn into it, as one more wave.
        } else if matches!(
            target.kind,
            Kind::Struck | Kind::Plucked | Kind::Bowed | Kind::Blown
        ) {
            let struck = matches!(target.kind, Kind::Struck | Kind::Plucked);
            parameter = match crate::lines::carries(&source, from.output) {
                crate::lines::Carries::Pitch => Some(Param::Frequency),
                crate::lines::Carries::Event if struck => Some(Param::Trigger),
                crate::lines::Carries::Event => Some(Param::Gate),
                // Sound sets it in motion too.
                crate::lines::Carries::Signal => None,
            };
            if parameter.is_some() {
                amount = 1.0;
                offset = 0.0;
                mapping = Mapping::Replace;
            }
        } else if !target.kind.has_input() {
            parameter = Some(match target.kind {
                Kind::Adsr => Param::Gate,
                Kind::Wavetable => match crate::lines::carries(&source, from.output) {
                    crate::lines::Carries::Pitch => Param::Frequency,
                    _ => Param::Position,
                },
                Kind::Synth => match crate::lines::carries(&source, from.output) {
                    crate::lines::Carries::Pitch => Param::Frequency,
                    crate::lines::Carries::Event => Param::Gate,
                    crate::lines::Carries::Signal => Param::Cutoff,
                },
                Kind::PianoRoll => Param::ClockInput,
                Kind::Keyboard => Param::Note,
                Kind::Steps | Kind::Curve => Param::Position,
                Kind::Dc => Param::Value,
                _ => Param::Frequency,
            });
            amount = parameter.unwrap().default_amount();
            mapping = Mapping::Replace;
            if target.kind == Kind::Wavetable && parameter == Some(Param::Position) {
                amount = 1.0;
                if source.kind == Kind::Lfo || source.kind == Kind::Osc {
                    // −1…1 becomes 0…1.
                    amount = 0.5;
                    offset = 0.5;
                }
            } else if target.kind == Kind::Wavetable {
                amount = 1.0;
            }
            if target.kind == Kind::Synth {
                match parameter {
                    // The pitch of whichever source, as it is.
                    Some(Param::Frequency | Param::Gate) => amount = 1.0,
                    // Moves the filter around where it is.
                    _ => {
                        amount = 2.0;
                        mapping = Mapping::Octaves;
                    }
                }
            }
            if source.data.is_some() && matches!(target.kind, Kind::Osc | Kind::Lfo) {
                amount = 880.0;
                offset = 110.0;
            }
        }
    }
    if (from.output == Output::Main || from.output.voice().is_some_and(|(_, port)| port == 0))
        && matches!(
            source.kind,
            Kind::Keyboard | Kind::PianoRoll | Kind::Transpose
        )
        && matches!(parameter, Some(Param::Frequency | Param::Cutoff))
    {
        amount = 1.0;
        offset = 0.0;
        mapping = Mapping::Replace;
    }
    let e = project.element_mut(wire).unwrap();
    if let Drawing::Arrow { to, .. } = &mut e.drawing {
        to.parameter = parameter;
    }
    e.conversion = conversion;
    e.amount = amount;
    e.offset = offset;
    e.mapping = mapping;
    if parameter == Some(Param::Trigger)
        && matches!(target.kind, Kind::AudioFile | Kind::Sampler | Kind::Tts)
    {
        if let Some(text) = project.element_mut(target_id).and_then(|e| e.text_mut()) {
            Param::Loop.write(text, 0.0);
        }
    }
    if let Some(parameter) = parameter {
        if let Some(exposed) = project
            .element_mut(target_id)
            .and_then(|e| e.exposed.as_mut())
        {
            if !exposed.contains(&parameter) {
                exposed.push(parameter);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Endpoint, INK};
    #[test]
    fn live_media_routes_whole_content_and_scalar_controls_explicitly() {
        let mut p = Project::empty();
        let ids: Vec<_> = ["TEXT\nhello", "PICTURE", "TEXT FX\nwords", "OSC"]
            .iter()
            .map(|text| {
                p.add(
                    Drawing::Rectangle {
                        position: [0.0; 2],
                        size: [200.0; 2],
                        text: (*text).into(),
                    },
                    INK,
                )
            })
            .collect();
        let whole = wire(&mut p, ids[0], ids[1], None);
        interpret_new_connection(&mut p, whole);
        assert_eq!(
            p.element(whole).unwrap().conversion,
            crate::media::Conversion::Media
        );
        let scalar = wire(&mut p, ids[3], ids[2], None);
        interpret_new_connection(&mut p, scalar);
        let graph = Graph::from_project(&p);
        assert!(graph.warnings.is_empty());
        assert_eq!(
            graph
                .edges
                .iter()
                .find(|e| e.id == scalar)
                .unwrap()
                .parameter,
            Some(Param::CharShift)
        );
        let bad = wire(&mut p, ids[3], ids[1], None);
        p.element_mut(bad).unwrap().conversion = crate::media::Conversion::Media;
        assert_eq!(Graph::from_project(&p).warnings.len(), 1);
        let duplicate = wire(&mut p, ids[2], ids[1], None);
        interpret_new_connection(&mut p, duplicate);
        assert_eq!(Graph::from_project(&p).warnings.len(), 2);
    }

    fn wire(p: &mut Project, from: Id, to: Id, parameter: Option<Param>) -> Id {
        p.add(
            Drawing::Arrow {
                from: Endpoint {
                    output: crate::parser::Output::Main,
                    position: [0.0; 2],
                    attached: Some(from),
                    parameter: None,
                },
                to: Endpoint {
                    output: crate::parser::Output::Main,
                    position: [0.0; 2],
                    attached: Some(to),
                    parameter,
                },
            },
            INK,
        )
    }
    #[test]
    fn every_piano_voice_routes_pitch_at_unity_and_survives_project_roundtrip() {
        use crate::parser::{Output, VOICE_OUTPUTS};
        let mut p = Project::empty();
        let roll = p.add(
            Drawing::Rectangle {
                position: [0.; 2],
                size: [650., 500.],
                text: "PIANO ROLL\nSEMITONES 12".into(),
            },
            INK,
        );
        let osc = p.add(
            Drawing::Rectangle {
                position: [800., 0.],
                size: [130., 80.],
                text: "OSC".into(),
            },
            INK,
        );
        for ports in VOICE_OUTPUTS {
            let id = wire(&mut p, roll, osc, None);
            if let Drawing::Arrow { from, .. } = &mut p.element_mut(id).unwrap().drawing {
                from.output = ports[0];
            }
            interpret_new_connection(&mut p, id);
            let cable = p.element(id).unwrap();
            assert_eq!(cable.mapping, Mapping::Replace);
            assert_eq!(cable.amount, 1.);
            assert!(matches!(
                cable.drawing,
                Drawing::Arrow {
                    to: Endpoint {
                        parameter: Some(Param::Frequency),
                        ..
                    },
                    ..
                }
            ));
        }
        let saved = serde_json::to_string(&p).unwrap();
        let restored: Project = serde_json::from_str(&saved).unwrap();
        let graph = Graph::from_project(&restored);
        assert!(graph.warnings.is_empty());
        assert_eq!(graph.nodes[0].module.semitones, 12.);
        assert_eq!(graph.edges.last().unwrap().output, Output::Voice8Pitch);
        assert_eq!(graph.edges.len(), 8);
    }
    #[test]
    fn independent_destinations_and_parallel_cables_are_retained() {
        let mut p = Project::default();
        wire(&mut p, 3, 4, Some(Param::Cutoff));
        wire(&mut p, 3, 4, Some(Param::Resonance));
        wire(&mut p, 3, 4, Some(Param::Cutoff));
        let g = Graph::from_project(&p);
        assert_eq!(g.edges.len(), 6);
        assert_eq!(
            g.edges
                .iter()
                .filter(|e| e.parameter == Some(Param::Cutoff))
                .count(),
            3
        );
        assert!(g.warnings.is_empty());
    }
    #[test]
    fn body_routing_never_depends_on_source() {
        let mut p = Project::default();
        wire(&mut p, 6, 5, None); // LFO directly to OUT
        let g = Graph::from_project(&p);
        assert!(g.edges.last().unwrap().parameter.is_none());
        assert_eq!(g.edges.iter().filter(|e| e.parameter.is_some()).count(), 1);
    }
    #[test]
    fn feedback_boundary_can_be_moved_without_changing_the_loop() {
        let mut p = Project::default();
        let back = wire(&mut p, 5, 4, None);
        let original = Graph::from_project(&p);
        assert!(
            original
                .edges
                .iter()
                .find(|e| e.id == back)
                .unwrap()
                .feedback
        );
        let forward = original
            .edges
            .iter()
            .find(|e| e.from == 1 && e.to == 2)
            .unwrap()
            .id;
        p.element_mut(forward).unwrap().timing = Timing::Delayed;
        p.element_mut(back).unwrap().timing = Timing::Immediate;
        let g = Graph::from_project(&p);
        assert_eq!(g.order.len(), g.nodes.len());
        assert!(g.edges.iter().find(|e| e.id == forward).unwrap().feedback);
        assert!(!g.edges.iter().find(|e| e.id == back).unwrap().feedback);
        assert!(g.warnings.is_empty());
        p.elements[2].translate([50.0, 10.0]);
        assert_eq!(g, Graph::from_project(&p));
    }
    #[test]
    fn unavailable_targets_are_reported_not_silently_ignored() {
        let mut p = Project::default();
        wire(&mut p, 4, 3, None);
        wire(&mut p, 3, 4, Some(Param::Gate));
        assert_eq!(Graph::from_project(&p).warnings.len(), 2);
    }
}
