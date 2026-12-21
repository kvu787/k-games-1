// What the modeler edits, its history, and the file it's saved as:
//
//     { "Mesh": { "Positions": [...], "Faces": [...], ... }, "Paints": [{ "Name": "Blue", "Paint": {...} }] }

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use json::Value;
use polygon_mesh::{Edge, Mesh, Selection, primitives};

use crate::paint::{MAXIMUM_PAINTS, Paint, default_paints};

const HISTORY: usize = 200;
pub const UNTITLED: &str = "Untitled";

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub mesh: Mesh,
    pub paints: Vec<Paint>,
    pub selection: Selection,
}

// What the last step put out of the history, for withdraw to put back.
struct Displaced {
    oldest: Option<(String, Snapshot)>,
    redo: Vec<(String, Snapshot)>,
    dirty: bool,
    version: u64,
}

pub struct Document {
    pub mesh: Mesh,
    pub paints: Vec<Paint>,
    pub selection: Selection,
    pub name: String,
    pub dirty: bool,
    undo: Vec<(String, Snapshot)>,
    redo: Vec<(String, Snapshot)>,
    displaced: Option<Displaced>,
    // Counts every change, for what's cached from the mesh.
    pub version: u64,
    // With the version they're of.
    edges: RefCell<Option<(u64, Rc<BTreeSet<Edge>>)>>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    pub fn new() -> Self {
        Self {
            mesh: primitives::cube(2.0),
            paints: default_paints(),
            selection: Selection::new(),
            name: UNTITLED.to_string(),
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            displaced: None,
            version: 1,
            edges: RefCell::new(None),
        }
    }

    pub fn edges(&self) -> Rc<BTreeSet<Edge>> {
        let mut cached = self.edges.borrow_mut();
        if let Some((version, edges)) = &*cached
            && *version == self.version
        {
            return edges.clone();
        }
        let edges = Rc::new(self.mesh.edges());
        *cached = Some((self.version, edges.clone()));
        edges
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            mesh: self.mesh.clone(),
            paints: self.paints.clone(),
            selection: self.selection.clone(),
        }
    }

    pub fn restore(&mut self, snapshot: Snapshot) {
        self.mesh = snapshot.mesh;
        self.paints = snapshot.paints;
        self.selection = snapshot.selection;
        self.displaced = None;
        self.version += 1;
    }

    // Adds a step to the history, unless nothing changed since `before`.
    pub fn commit(&mut self, name: &str, before: Snapshot) -> bool {
        if before == self.snapshot() {
            return false;
        }
        self.undo.push((name.to_string(), before));
        let oldest = (self.undo.len() > HISTORY).then(|| self.undo.remove(0));
        self.version += 1;
        self.displaced = Some(Displaced {
            oldest,
            redo: std::mem::take(&mut self.redo),
            dirty: self.dirty,
            version: self.version,
        });
        self.dirty = true;
        true
    }

    // Takes back the step that left the document at the version, if it's still
    // the last change. Unlike Undo, it leaves nothing to redo.
    pub fn withdraw(&mut self, version: u64) -> bool {
        if self.version != version {
            return false;
        }
        let Some(displaced) = self.displaced.take_if(|displaced| displaced.version == version) else {
            return false;
        };
        let (_, before) = self.undo.pop().expect("the step that displaced them is the last");
        self.restore(before);
        if let Some(oldest) = displaced.oldest {
            self.undo.insert(0, oldest);
        }
        self.redo = displaced.redo;
        self.dirty = displaced.dirty;
        true
    }

    // For a change that isn't a step of its own yet.
    pub fn touch(&mut self) {
        self.version += 1;
    }

    pub fn undo(&mut self) -> Option<String> {
        let (name, before) = self.undo.pop()?;
        let now = self.snapshot();
        self.restore(before);
        self.redo.push((name.clone(), now));
        self.dirty = true;
        Some(name)
    }

    pub fn redo(&mut self) -> Option<String> {
        let (name, after) = self.redo.pop()?;
        let now = self.snapshot();
        self.restore(after);
        self.undo.push((name.clone(), now));
        self.dirty = true;
        Some(name)
    }

    pub fn undo_name(&self) -> Option<&str> {
        self.undo.last().map(|(name, _)| name.as_str())
    }

    pub fn redo_name(&self) -> Option<&str> {
        self.redo.last().map(|(name, _)| name.as_str())
    }

    pub fn undo_steps(&self) -> usize {
        self.undo.len()
    }

    pub fn add_paint(&mut self, paint: Paint) -> Option<usize> {
        if self.paints.len() >= MAXIMUM_PAINTS {
            return None;
        }
        self.paints.push(paint);
        Some(self.paints.len() - 1)
    }

    // Faces that had the paint get the first one.
    pub fn remove_paint(&mut self, index: usize) -> bool {
        if self.paints.len() <= 1 || index >= self.paints.len() {
            return false;
        }
        self.paints.remove(index);
        for face in &mut self.mesh.faces {
            let material = face.material as usize;
            face.material = match material.cmp(&index) {
                std::cmp::Ordering::Less => material as u32,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => material as u32 - 1,
            };
        }
        true
    }

    pub fn to_json(&self) -> String {
        let mesh = json::parse(&self.mesh.to_json()).expect("PolygonMesh writes valid JSON");
        let paints = Value::Array(self.paints.iter().map(Paint::to_value).collect());
        Value::Object(vec![("Mesh".to_string(), mesh), ("Paints".to_string(), paints)]).to_json() + "\n"
    }

    pub fn from_json(text: &str, name: &str) -> Result<Document, String> {
        let root = json::parse(text).map_err(|error| format!("It isn't valid JSON, at line {}, column {}: {}.", error.line, error.column, error.message))?;
        let Some(mesh) = root.get("Mesh") else {
            return Err("It has no Mesh.".to_string());
        };
        let mesh = Mesh::from_json(&mesh.to_json())?;
        let paints = match root.get("Paints") {
            Some(Value::Array(items)) => items.iter().map(Paint::from_value).collect::<Result<Vec<Paint>, String>>()?,
            Some(other) => return Err(format!("Its Paints must be a list, not {}.", other.describe())),
            None => default_paints(),
        };
        if paints.is_empty() || paints.len() > MAXIMUM_PAINTS {
            return Err(format!("It must have from 1 to {MAXIMUM_PAINTS} paints, not {}.", paints.len()));
        }
        if let Some(face) = mesh.faces.iter().position(|face| face.material as usize >= paints.len()) {
            return Err(format!("Face {face} has paint {}, but there are only {} paints.", mesh.faces[face].material, paints.len()));
        }
        Ok(Document {
            mesh,
            paints,
            name: name.to_string(),
            ..Document::new()
        })
    }

    pub fn save(&mut self, folder: &Path) -> Result<PathBuf, String> {
        self.mesh.validate().map_err(|error| format!("The model can't be saved: {error}"))?;
        std::fs::create_dir_all(folder).map_err(|error| format!("Couldn't make the folder {}: {error}.", folder.display()))?;
        let path = file_path(folder, &self.name);
        write_replacing(&path, &self.to_json()).map_err(|error| format!("Couldn't write {}: {error}.", path.display()))?;
        self.dirty = false;
        Ok(path)
    }

    pub fn open(folder: &Path, name: &str) -> Result<Document, String> {
        let path = file_path(folder, name);
        let text = std::fs::read_to_string(&path).map_err(|error| format!("Couldn't read {}: {error}.", path.display()))?;
        Document::from_json(&text, name).map_err(|error| format!("{}: {error}", path.display()))
    }

    pub fn export_obj(&self, folder: &Path) -> Result<PathBuf, String> {
        std::fs::create_dir_all(folder).map_err(|error| format!("Couldn't make the folder {}: {error}.", folder.display()))?;
        let path = folder.join(format!("{}.obj", self.name));
        write_replacing(&path, &self.mesh.to_obj()).map_err(|error| format!("Couldn't write {}: {error}.", path.display()))?;
        Ok(path)
    }
}

pub fn file_path(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}.json"))
}

// Through a file beside it, so that a save that fails leaves the last one
// whole.
fn write_replacing(path: &Path, contents: &str) -> std::io::Result<()> {
    let mut partial = path.as_os_str().to_owned();
    partial.push(".partial");
    let partial = PathBuf::from(partial);
    let write = || -> std::io::Result<()> {
        let mut file = std::fs::File::create(&partial)?;
        file.write_all(contents.as_bytes())?;
        file.sync_all()
    };
    let written = write().and_then(|()| std::fs::rename(&partial, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    written
}

pub fn saved_names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| {
                    let path = entry.path();
                    (path.extension().is_some_and(|extension| extension == "json")).then(|| path.file_stem()?.to_str().map(str::to_string)).flatten()
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

// Windows takes a device's name with any extension: writing to NUL.json
// "succeeds", into nowhere.
pub fn valid_name(name: &str) -> bool {
    let name = name.trim();
    let device = {
        let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
        matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|digit: char| digit.is_ascii_digit()))
    };
    !name.is_empty()
        && name.len() <= 64
        && !name.chars().any(|character| "<>:\"/\\|?*".contains(character) || character.is_control())
        && !name.ends_with('.')
        && !device
}
