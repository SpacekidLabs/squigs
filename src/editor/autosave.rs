//! Crash recovery. A worker thread writes the unsaved sketch to a private recovery
//! folder; the sketch file itself is never touched. A file lock tells a crashed
//! process (lock released by the system) from another running copy of the app.
use serde::{Deserialize, Serialize};
use squigs::{model::Project, project};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Shortest time between two background saves.
pub(super) const INTERVAL: Duration = Duration::from_secs(2);

#[derive(Serialize, Deserialize)]
struct Snapshot {
    /// The sketch file this work belongs to, if it was ever saved.
    path: Option<PathBuf>,
    /// Seconds since 1970, for display and ordering.
    time: u64,
    project: String,
}

enum Job {
    Save(Box<Project>, Option<PathBuf>),
    /// Nothing unsaved is left, so there is nothing to recover.
    Clear,
    Stop,
}

pub(super) struct Autosave {
    jobs: mpsc::Sender<Job>,
    results: mpsc::Receiver<Result<Duration, String>>,
    worker: Option<std::thread::JoinHandle<()>>,
    file: PathBuf,
    lock_path: PathBuf,
    _lock: File,
    /// What the recovery file holds or will hold once the worker is idle.
    last: Option<Project>,
    next: Instant,
    busy: bool,
}

/// Work left behind by a process that didn't close normally.
pub(super) struct Recovered {
    file: PathBuf,
    lock_path: PathBuf,
    _lock: File,
    pub time: u64,
    pub path: Option<PathBuf>,
    pub project: Project,
}

fn lock_file(path: &Path) -> Option<File> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .ok()?;
    file.try_lock().ok()?;
    Some(file)
}

fn write(file: &Path, project: &Project, path: Option<&Path>) -> Result<(), String> {
    let project = serde_json::to_string(project).map_err(|e| e.to_string())?;
    let data = serde_json::to_string(&Snapshot {
        path: path.map(Path::to_owned),
        time: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        project,
    })
    .map_err(|e| e.to_string())?;
    let temp = file.with_extension("tmp");
    fs::write(&temp, data).map_err(|e| e.to_string())?;
    fs::rename(&temp, file).map_err(|e| e.to_string())
}

impl Autosave {
    pub fn start(dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let name = format!("{}-{nanos}", std::process::id());
        let file = dir.join(format!("{name}.json"));
        let lock_path = dir.join(format!("{name}.lock"));
        let lock = lock_file(&lock_path).ok_or("The recovery file is in use.")?;
        let (jobs, rx) = mpsc::channel();
        let (tx, results) = mpsc::channel();
        let target = file.clone();
        let worker = std::thread::Builder::new()
            .name("squigs-autosave".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    match job {
                        Job::Save(project, path) => {
                            let start = Instant::now();
                            let result = write(&target, &project, path.as_deref());
                            let _ = tx.send(result.map(|()| start.elapsed()));
                        }
                        Job::Clear => {
                            let _ = fs::remove_file(&target);
                        }
                        Job::Stop => break,
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            jobs,
            results,
            worker: Some(worker),
            file,
            lock_path,
            _lock: lock,
            last: None,
            next: Instant::now(),
            busy: false,
        })
    }

    /// Called every frame. Sends a copy to the worker when there is something new,
    /// at most one at a time, and says how soon to call again.
    pub fn poll(
        &mut self,
        project: &Project,
        saved: &Project,
        path: Option<&Path>,
        now: Instant,
    ) -> (Option<Duration>, Option<String>) {
        let mut error = None;
        while let Ok(result) = self.results.try_recv() {
            self.busy = false;
            match result {
                // A sketch full of large files takes longer to write; leave the
                // disk idle most of the time.
                Ok(took) => self.next = now + INTERVAL.max(took * 10),
                Err(e) => {
                    self.last = None;
                    self.next = now + Duration::from_secs(30);
                    error = Some(format!("Autosave failed: {e}"));
                }
            }
        }
        if project == saved {
            if self.last.take().is_some() || self.busy {
                let _ = self.jobs.send(Job::Clear);
            }
            return (None, error);
        }
        if self.last.as_ref() == Some(project) {
            return (None, error);
        }
        if self.busy || now < self.next {
            let wait = self.next.saturating_duration_since(now);
            return (Some(wait.max(Duration::from_millis(100))), error);
        }
        let copy = project.clone();
        self.last = Some(copy.clone());
        self.busy = self
            .jobs
            .send(Job::Save(Box::new(copy), path.map(Path::to_owned)))
            .is_ok();
        (Some(Duration::from_millis(100)), error)
    }

    /// Take over a crashed process's file, so it stays recoverable until this
    /// process has written its own copy.
    pub fn adopt(&mut self, recovered: Recovered) {
        if fs::rename(&recovered.file, &self.file).is_ok() {
            let _ = fs::remove_file(&recovered.lock_path);
        }
        self.last = None;
        self.next = Instant::now();
    }

    /// Normal exit. Unsaved work that was not answered by the prompt stays recoverable.
    pub fn finish(&mut self, project: &Project, saved: &Project, path: Option<&Path>) {
        let _ = self.jobs.send(if project == saved {
            Job::Clear
        } else {
            Job::Save(Box::new(project.clone()), path.map(Path::to_owned))
        });
        let _ = self.jobs.send(Job::Stop);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        let _ = fs::remove_file(&self.lock_path);
    }
}

impl Recovered {
    pub fn discard(self) {
        let _ = fs::remove_file(&self.file);
        let _ = fs::remove_file(&self.lock_path);
    }
    pub fn describe(&self) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let minutes = now.saturating_sub(self.time) / 60;
        let age = match minutes {
            0 => "less than a minute ago".to_owned(),
            1..=59 => format!("{minutes} min ago"),
            60..=2879 => format!("{} h ago", minutes / 60),
            _ => format!("{} days ago", minutes / 1440),
        };
        match &self.path {
            Some(path) => format!(
                "{} · unsaved changes to {} · {age}",
                self.project.title,
                path.file_name().unwrap_or_default().to_string_lossy()
            ),
            None => format!("{} · never saved · {age}", self.project.title),
        }
    }
}

/// Everything recoverable in `dir`, newest first. Files that can't be read are left alone.
pub(super) fn scan(dir: &Path) -> Vec<Recovered> {
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut found = vec![];
    for file in entries.flatten().map(|e| e.path()) {
        if file.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let lock_path = file.with_extension("lock");
        let Some(lock) = lock_file(&lock_path) else {
            continue; // still running
        };
        let snapshot = fs::read_to_string(&file)
            .ok()
            .and_then(|data| serde_json::from_str::<Snapshot>(&data).ok())
            .and_then(|s| Some((project::decode(&s.project).ok()?, s.path, s.time)));
        if let Some((project, path, time)) = snapshot {
            found.push(Recovered {
                file,
                lock_path,
                _lock: lock,
                time,
                path,
                project,
            });
        }
    }
    found.sort_by_key(|r| std::cmp::Reverse(r.time));
    found
}

impl super::Editor {
    pub(super) fn start_autosave(&mut self) {
        let Some(home) = std::env::var_os("HOME") else {
            return;
        };
        self.start_autosave_in(&PathBuf::from(home).join(".squigs/recovery"));
    }
    fn start_autosave_in(&mut self, dir: &Path) {
        self.recovered = scan(dir);
        match Autosave::start(dir) {
            Ok(autosave) => self.autosave = Some(autosave),
            Err(e) => self.message = format!("Autosave is off: {e}"),
        }
    }
    pub(super) fn poll_autosave(&mut self, ctx: &eframe::egui::Context) {
        // Keep an untouched crash file untouched until the question is answered.
        let Some(autosave) = &mut self.autosave else {
            return;
        };
        let (again, error) = autosave.poll(
            &self.project,
            &self.saved,
            self.path.as_deref(),
            Instant::now(),
        );
        if let Some(wait) = again {
            ctx.request_repaint_after(wait);
        }
        if let Some(error) = error {
            self.notify(ctx, error);
        }
    }
    pub(super) fn finish_autosave(&mut self) {
        if let Some(mut autosave) = self.autosave.take() {
            autosave.finish(&self.project, &self.saved, self.path.as_deref());
        }
    }
    /// Offers work left by a crash. Recovered work has no file of its own: Save asks
    /// where to put it, so the original file can't be overwritten silently.
    pub(super) fn recovery_ui(&mut self, ctx: &eframe::egui::Context) {
        if self.recovered.is_empty() || self.confirm.is_some() {
            return;
        }
        let description = self.recovered[0].describe();
        let (mut recover, mut discard, mut later) = (false, false, false);
        eframe::egui::Modal::new("recovery".into()).show(ctx, |ui| {
            ui.heading("Recover your sketch?");
            ui.label("Squigs didn't close normally, and this work wasn't saved:");
            ui.label(eframe::egui::RichText::new(description).strong());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                recover = ui.button("Recover").clicked();
                discard = ui.button("Discard").clicked();
                later = ui.button("Ask next time").clicked();
            });
        });
        if recover {
            self.recover(ctx);
        } else if discard {
            self.recovered.remove(0).discard();
        } else if later {
            self.recovered.clear();
        }
    }
    fn recover(&mut self, ctx: &eframe::egui::Context) {
        let mut recovered = self.recovered.remove(0);
        self.close_inspector();
        let project = std::mem::replace(&mut recovered.project, Project::empty());
        let before = std::mem::replace(&mut self.project, project);
        self.history.record(before, &self.project);
        self.saved = Project::empty();
        self.lesson = None;
        self.path = None;
        self.recovered_from = recovered.path.clone();
        self.selection.clear();
        self.fitted = false;
        if let Some(autosave) = &mut self.autosave {
            autosave.adopt(recovered);
        }
        // Any others are offered at the next start.
        self.recovered.clear();
        self.notify(ctx, "Sketch recovered. Save it to keep it.");
    }
}

#[cfg(test)]
mod tests {
    use super::super::Editor;
    use super::*;
    use eframe::egui;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("squigs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }
    fn editor(dir: &Path) -> Editor {
        let mut e = Editor::create(egui::Context::default());
        e.start_autosave_in(dir);
        e
    }
    /// Poll like the app does until the worker has written `title`.
    fn wait_for(e: &mut Editor, title: &str) {
        let start = Instant::now();
        let ctx = e.context.clone();
        loop {
            e.poll_autosave(&ctx);
            let file = &e.autosave.as_ref().unwrap().file;
            if fs::read_to_string(file).is_ok_and(|s| s.contains(title)) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "no autosave");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    /// What a crash leaves behind: the file stays and the system drops the lock.
    fn crash(mut e: Editor) {
        e.autosave.take();
    }

    #[test]
    fn a_crash_loses_a_few_seconds_and_recovery_never_touches_the_sketch_file() {
        let dir = temp("recover");
        let sketch = dir.join("mine.squigs");
        fs::create_dir_all(&dir).unwrap();
        let recovery = dir.join("recovery");
        let mut e = editor(&recovery);
        e.project.title = "On disk".into();
        project::save(&sketch, &e.project).unwrap();
        let on_disk = fs::read(&sketch).unwrap();
        e.saved = e.project.clone();
        e.path = Some(sketch.clone());
        e.project.title = "First edit".into();
        wait_for(&mut e, "First edit");
        e.project.title = "Second edit".into();
        let start = Instant::now();
        wait_for(&mut e, "Second edit");
        assert!(start.elapsed() < INTERVAL + Duration::from_secs(2));

        // A second copy of the app doesn't offer work that is still open.
        assert!(scan(&recovery).is_empty());
        crash(e);

        let mut e = editor(&recovery);
        assert_eq!(e.recovered.len(), 1);
        assert_eq!(e.recovered[0].path.as_deref(), Some(sketch.as_path()));
        let ctx = e.context.clone();
        e.recover(&ctx);
        assert_eq!(e.project.title, "Second edit");
        assert!(e.dirty());
        assert_eq!(e.path, None, "Save must ask where to put recovered work");
        assert_eq!(e.recovered_from, Some(sketch.clone()));
        assert_eq!(fs::read(&sketch).unwrap(), on_disk);
        // A crash right after recovering loses nothing either.
        crash(e);
        let e = editor(&recovery);
        assert_eq!(e.recovered[0].project.title, "Second edit");
        crash(e);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn discarding_removes_it_and_asking_later_keeps_it() {
        let dir = temp("discard");
        let mut e = editor(&dir);
        e.project.title = "Unsaved".into();
        wait_for(&mut e, "Unsaved");
        crash(e);
        let mut e = editor(&dir);
        e.recovered.clear(); // Ask next time
        crash(e);
        let mut e = editor(&dir);
        e.recovered.remove(0).discard();
        crash(e);
        assert!(scan(&dir).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saved_work_and_a_normal_exit_leave_nothing_to_recover() {
        let dir = temp("normal-exit");
        let mut e = editor(&dir);
        e.project.title = "Unsaved".into();
        wait_for(&mut e, "Unsaved");
        e.saved = e.project.clone();
        let ctx = e.context.clone();
        e.poll_autosave(&ctx);
        e.finish_autosave();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        // Quitting without the save prompt keeps unsaved work.
        let mut e = editor(&dir);
        e.project.title = "Never asked".into();
        e.finish_autosave();
        let found = scan(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].project.title, "Never asked");
        drop(found);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn damaged_recovery_files_are_ignored() {
        let dir = temp("damaged");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("1-1.json"), "{").unwrap();
        fs::write(
            dir.join("1-2.json"),
            r#"{"path":null,"time":1,"project":"{}"}"#,
        )
        .unwrap();
        assert!(scan(&dir).is_empty());
        assert!(dir.join("1-1.json").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
