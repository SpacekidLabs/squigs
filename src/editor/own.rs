use super::*;
use squigs::own;

impl Editor {
    pub(super) fn start_modules(&mut self) {
        if let Some(home) = std::env::var_os("HOME") {
            self.start_modules_in(PathBuf::from(home).join(".squigs/modules"));
        }
    }
    pub(super) fn start_modules_in(&mut self, dir: PathBuf) {
        self.own_modules = own::list(&dir);
        self.modules_dir = Some(dir);
    }
    /// A box just named after one of your modules becomes it. Part of the same undo step.
    pub(super) fn bring_in_module(&mut self, id: Id) {
        let Some(dir) = self.modules_dir.clone() else {
            return;
        };
        let Some(e) = self.project.element(id) else {
            return;
        };
        let Drawing::Rectangle { text, .. } = &e.drawing else {
            return;
        };
        if e.group.is_some() || e.module().is_some() {
            return;
        }
        let name = own::name_of(text);
        let unchanged = self.edit_before.as_ref().is_some_and(|before| {
            before
                .element(id)
                .is_some_and(|old| old.drawing == e.drawing)
        });
        if unchanged || !own::exists(&dir, &name) {
            return;
        }
        match own::load(&dir, &name) {
            Ok(module) => {
                if let Some(frame) = self.project.become_module(id, module) {
                    self.selection = [frame].into();
                }
            }
            Err(error) => {
                let ctx = self.context.clone();
                self.notify(&ctx, format!("{name}: {error}"));
            }
        }
    }
    pub(super) fn save_module(&mut self, frame: Id) {
        let Some(dir) = self.modules_dir.clone() else {
            return;
        };
        let result = own::extract(&self.project, frame).and_then(|module| {
            own::save(&dir, &module)?;
            Ok(module.title)
        });
        let text = match result {
            Ok(name) => {
                self.own_modules = own::list(&dir);
                format!("{name} is in your modules. Write its name in any box.")
            }
            Err(error) => error,
        };
        let ctx = self.context.clone();
        self.notify(&ctx, text);
    }
    /// In the menu of a selected frame.
    pub(super) fn save_module_ui(&mut self, ui: &mut egui::Ui) {
        let frame = self
            .project
            .elements
            .iter()
            .find(|e| e.group.is_some() && self.selection.contains(&e.id));
        let Some((id, Drawing::Rectangle { text, .. })) = frame.map(|e| (e.id, &e.drawing)) else {
            return;
        };
        let name = own::name_of(text);
        let label = if self.own_modules.contains(&name) {
            format!("Replace {name} in your modules")
        } else {
            format!("Save {name} to your modules")
        };
        if ui
            .button(label)
            .on_hover_text("Sketches that already use a module keep their own copy.")
            .clicked()
        {
            self.save_module(id);
            ui.close_menu();
        }
    }
    /// At the top of the module list.
    pub(super) fn own_modules_ui(&mut self, ui: &mut egui::Ui) {
        let query = self.module_query.to_uppercase();
        let names: Vec<_> = self
            .own_modules
            .iter()
            .filter(|name| name.contains(query.trim()))
            .cloned()
            .collect();
        if names.is_empty() {
            return;
        }
        ui.add_space(10.0);
        ui.label(egui::RichText::new("YOURS").size(10.0).color(MUTED));
        for name in names {
            ui.push_id(("own", &name), |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .button("+")
                        .on_hover_text(format!("Place {name}"))
                        .clicked()
                    {
                        self.place_own_module(&name);
                    }
                    ui.label(egui::RichText::new(&name).strong().color(color(INK)));
                });
            });
        }
    }
    fn place_own_module(&mut self, name: &str) {
        let Some(dir) = &self.modules_dir else {
            return;
        };
        match own::load(dir, name) {
            Ok(module) => {
                self.close_inspector();
                let before = self.project.clone();
                let center = self.world(self.canvas.center());
                if let Some(id) = self.project.add_module(module, center) {
                    self.history.record(before, &self.project);
                    self.tool = Tool::Select;
                    self.selection = [id].into();
                    self.sync_graph();
                }
            }
            Err(error) => {
                let ctx = self.context.clone();
                self.notify(&ctx, format!("{name}: {error}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writing_the_name_in_a_box_brings_the_module_in() {
        let dir = std::env::temp_dir().join(format!("squigs-mods-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut e = Editor::create(egui::Context::default());
        let _ = e.context.run(Default::default(), |_| {});
        assert!(
            e.modules_dir.is_none(),
            "tests have no library of their own accord"
        );
        e.start_modules_in(dir.clone());
        e.project = squigs::recipes::build("A first voice").unwrap();
        e.selection = e.project.elements.iter().take(2).map(|e| e.id).collect();
        e.frame_selection();
        let frame = e.inspector.unwrap();
        *e.project.element_mut(frame).unwrap().text_mut().unwrap() = "my voice".into();
        e.close_inspector();
        e.save_module(frame);
        assert_eq!(e.own_modules, ["MY VOICE"]);
        // A clash is refused, with a reason.
        *e.project.element_mut(frame).unwrap().text_mut().unwrap() = "osc".into();
        e.save_module(frame);
        assert!(e.message.contains("built-in"), "{}", e.message);
        assert_eq!(e.own_modules, ["MY VOICE"]);

        let mut p = Project::empty();
        let id = p.add(
            Drawing::Rectangle {
                position: [0.0; 2],
                size: [144.0, 64.0],
                text: String::new(),
            },
            INK,
        );
        e.project = p;
        let start = e.project.clone();
        e.edit_label(id);
        *e.project.element_mut(id).unwrap().text_mut().unwrap() = "My Voice".into();
        e.close_inspector();
        e.sync_graph();
        assert!(e.project.element(id).is_none());
        assert_eq!(e.graph.nodes.len(), 2);
        assert_eq!(e.graph.edges.len(), 1);
        e.undo();
        assert_eq!(e.project, start, "one step");
        // An old sketch with a note of that name stays as it is, also when looked at.
        *e.project.element_mut(id).unwrap().text_mut().unwrap() = "MY VOICE".into();
        let start = e.project.clone();
        e.sync_graph();
        e.edit_label(id);
        e.close_inspector();
        assert_eq!(e.project, start);
        e.place_own_module("MY VOICE");
        assert_eq!(e.graph.nodes.len(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
