use std::path::{Path, PathBuf};

use gui_1::{Event, Headless, Key, Modifiers};
use mesh_modeler::document::{self, Document};
use mesh_modeler::modeler::Modeler;
use mesh_modeler::paint::{MAXIMUM_PAINTS, Paint};
use polygon_mesh::{Edge, primitives};

fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("MeshModelerFiles").join(test);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_document_keeps_its_mesh_creases_and_paints_through_json() {
    let mut document = Document::new();
    document.mesh = primitives::torus(1.0, 0.25, 12, 8);
    document.mesh.assign_material([3, 4], 2);
    document.mesh.set_crease(Edge::new(0, 1), 2.5);
    document.paints[1].set_color(gui_1::Color::hex(0x336699));
    document.paints[1].parameters.shift = 0.25;
    document.paints[1].name = "Steel".to_string();
    let text = document.to_json();
    let read = Document::from_json(&text, "Torus").unwrap();
    assert_eq!(read.mesh, document.mesh);
    assert_eq!(read.paints.len(), document.paints.len());
    assert_eq!(read.paints[1].name, "Steel");
    assert!((read.paints[1].parameters.shift - 0.25).abs() < 1e-9);
    assert_eq!(read.paints[1].color().to_hex(), document.paints[1].color().to_hex());
    assert_eq!(read.name, "Torus");
    assert!(!read.dirty);
}

#[test]
fn wrong_files_say_what_s_wrong() {
    let error = |text: &str| Document::from_json(text, "Wrong").err().unwrap();
    assert!(error("{").contains("isn't valid JSON"));
    assert!(error("{}").contains("no Mesh"));
    let cube = Document::new().to_json();
    let no_paints = cube.replace("\"Paints\"", "\"Unused\"");
    assert_eq!(Document::from_json(&no_paints, "Cube").unwrap().paints.len(), 4);
    let mut many = Document::new();
    many.paints = (0..=MAXIMUM_PAINTS).map(|index| Paint::new(&format!("P{index}"), 0x808080)).collect();
    assert!(error(&many.to_json()).contains("from 1 to 16 paints"));
    let mut painted = Document::new();
    painted.mesh.faces[2].material = 7;
    assert!(error(&painted.to_json()).contains("Face 2 has paint 7"));
}

#[test]
fn names_are_checked_for_what_windows_forbids() {
    for good in ["Cube", "My model 2", "a.b"] {
        assert!(document::valid_name(good), "{good}");
    }
    for bad in ["", "   ", "a/b", "a:b", "what?", "dot.", "a\tb", "NUL", "nul", "con", "COM1", "lpt9", "Aux.old"] {
        assert!(!document::valid_name(bad), "{bad:?}");
    }
    for good in ["Null", "Console", "COM", "LPT10", "Nulls"] {
        assert!(document::valid_name(good), "{good}");
    }
}

#[test]
fn a_broken_mesh_refuses_to_save() {
    let folder = folder("Broken");
    let mut app = Headless::new(Modeler::new(folder.clone()));
    app.frames(2);
    app.program.document.mesh.positions[0][0] = f32::INFINITY;
    app.program.name_draft = "Broken".to_string();
    let problem = app.program.document.save(&folder).unwrap_err();
    assert!(problem.contains("can't be saved"), "{problem}");
    assert!(std::fs::read_dir(&folder).unwrap().next().is_none(), "nothing was written");
}

// A hard link to the old file keeps what it had only if the save replaced the
// file, which is what leaves the last save whole if one fails.
#[test]
fn saving_and_exporting_replace_the_old_file_rather_than_writing_into_it() {
    let folder = folder("Replace");
    let mut document = Document::new();
    document.name = "Kept".to_string();
    let model = document.save(&folder).unwrap();
    let obj = document.export_obj(&folder).unwrap();
    let old = [model, obj].map(|path| {
        let link = PathBuf::from(format!("{}.old", path.display()));
        std::fs::hard_link(&path, &link).unwrap();
        (link, std::fs::read_to_string(&path).unwrap())
    });
    document.mesh = primitives::torus(1.0, 0.25, 12, 8);
    document.save(&folder).unwrap();
    document.export_obj(&folder).unwrap();
    for (link, text) in &old {
        assert_eq!(&std::fs::read_to_string(link).unwrap(), text, "{}", link.display());
    }
    assert_eq!(Document::open(&folder, "Kept").unwrap().mesh, document.mesh);
    let mut names: Vec<String> = std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["Kept.json", "Kept.json.old", "Kept.obj", "Kept.obj.old"]);
}

#[test]
fn save_as_open_and_new_go_through_their_dialogs() {
    let folder = folder("Dialogs");
    let mut app = Headless::new(Modeler::new(folder.clone()));
    app.frames(2);
    app.key(Key::A);
    app.key_with(Modifiers::CONTROL, Key::S);
    assert_eq!(app.program.prompt.map(|prompt| prompt.name()), Some("SaveAs"));
    app.program.name_draft = "a/b".to_string();
    app.click("SaveAs/Primary");
    assert!(app.program.prompt_error.as_deref().unwrap().contains("can't be empty"));
    assert_eq!(app.program.prompt.map(|prompt| prompt.name()), Some("SaveAs"));
    assert_eq!(app.program.document.name, document::UNTITLED);
    app.program.name_draft = document::UNTITLED.to_string();
    app.click("SaveAs/Primary");
    assert!(app.program.prompt_error.as_deref().unwrap().contains("a name of its own"));
    assert_eq!(app.program.prompt.map(|prompt| prompt.name()), Some("SaveAs"));
    assert!(!folder.join("Untitled.json").exists());
    app.program.name_draft = "Box".to_string();
    app.click("SaveAs/Primary");
    assert!(app.program.prompt.is_none());
    assert!(folder.join("Box.json").is_file());
    assert_eq!(app.program.document.name, "Box");
    assert!(!app.program.document.dirty);

    app.key_with(Modifiers::ALT, Key::A);
    let center = app.program.view.center();
    app.click_point(center);
    app.key(Key::E);
    app.key(Key::ENTER);
    assert!(app.program.document.dirty);
    app.key_with(Modifiers::CONTROL, Key::S);
    assert!(app.program.prompt.is_none());
    assert!(!app.program.document.dirty);
    let saved = Document::open(&folder, "Box").unwrap();
    assert_eq!(saved.mesh.faces.len(), 10);

    app.key_with(Modifiers::ALT, Key::A);
    app.key_with(Modifiers::CONTROL, Key::N);
    assert_eq!(app.program.prompt.map(|prompt| prompt.name()), Some("Unsaved"));
    app.click("Unsaved/Close");
    assert_eq!(app.program.document.name, "Box");
    app.key_with(Modifiers::CONTROL, Key::N);
    app.click("Unsaved/Secondary");
    assert_eq!(app.program.document.name, document::UNTITLED);
    assert_eq!(app.program.document.mesh.faces.len(), 6);

    app.key_with(Modifiers::CONTROL, Key::O);
    assert_eq!(app.program.prompt.map(|prompt| prompt.name()), Some("OpenModel"));
    assert_eq!(app.program.saved_names, vec!["Box".to_string()]);
    app.click("OpenModel/Primary");
    assert_eq!(app.program.document.name, "Box");
    assert_eq!(app.program.document.mesh.faces.len(), 10);
    assert!(app.program.prompt.is_none());

    app.key_with(Modifiers::CONTROL, Key::E);
    let obj = std::fs::read_to_string(folder.join("Box.obj")).unwrap();
    assert_eq!(obj.lines().filter(|line| line.starts_with("f ")).count(), 10);
}

#[test]
fn saving_an_untitled_model_from_the_unsaved_dialog_asks_for_its_name_then_goes_on() {
    let folder = folder("SaveThenNew");
    let mut app = Headless::new(Modeler::new(folder.clone()));
    app.frames(2);
    app.key(Key::A);
    app.key_with(Modifiers::CONTROL, Key::N);
    app.click("Unsaved/Primary");
    assert_eq!(app.program.prompt.map(|prompt| prompt.name()), Some("SaveAs"));
    app.program.name_draft = "First".to_string();
    app.click("SaveAs/Primary");
    assert!(folder.join("First.json").is_file());
    assert_eq!(app.program.document.name, document::UNTITLED);
    assert!(app.program.prompt.is_none());
}

// Each document counts its versions from 1, so the new one may be at the
// version of the one that it replaces.
#[test]
fn the_view_draws_the_model_that_open_or_new_brings_on_its_frame() {
    let folder = folder("Redrawn");
    let mut torus = Document::new();
    torus.mesh = primitives::torus(1.0, 0.25, 12, 8);
    torus.name = "Torus".to_string();
    torus.save(&folder).unwrap();
    let mut app = Headless::new(Modeler::new(folder.clone()));
    app.frames(2);
    let version = app.program.document.version;
    let cube = app.program.scene.triangles.indices.len();
    assert_eq!(cube, 6 * 2 * 3);

    app.key_with(Modifiers::CONTROL, Key::O);
    app.press("OpenModel/Primary");
    assert_eq!(app.program.document.name, "Torus");
    assert_eq!(app.program.document.version, version, "the case: the two documents are at one version");
    let drawn = app.program.scene.version;
    assert_eq!(app.program.scene.triangles.indices.len(), 12 * 8 * 2 * 3);
    app.release();

    app.send(&[Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::N)]);
    assert_eq!(app.program.document.name, document::UNTITLED);
    assert_eq!(app.program.document.version, version);
    assert_eq!(app.program.scene.triangles.indices.len(), cube);
    assert!(app.program.scene.version > drawn, "the GPU's copy is remade too");
    app.send(&[Event::KeyReleased(Key::N), Event::KeyReleased(Key::CONTROL)]);
}

#[test]
fn saving_while_a_paint_is_renamed_leaves_the_model_saved() {
    let folder = folder("RenameThenSave");
    let mut app = Headless::new(Modeler::new(folder.clone()));
    app.frames(2);
    app.program.document.name = "Named".to_string();
    app.click("Paint/Name").type_text("x");
    assert!(app.program.paint_edit.is_some(), "the rename is under way");
    app.key_with(Modifiers::CONTROL, Key::S);
    assert!(!app.program.document.dirty);
    assert_eq!(app.program.document.undo_name(), Some("Edit paint"));
    let renamed = app.program.document.paints[0].name.clone();
    assert!(renamed.ends_with('x'), "{renamed}");
    assert_eq!(Document::open(&folder, "Named").unwrap().paints[0].name, renamed);
    app.click("Paint/Hex");
    assert!(!app.program.document.dirty);
    assert!(app.program.paint_edit.is_none());
}
