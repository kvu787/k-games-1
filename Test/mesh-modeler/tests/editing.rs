use std::path::{Path, PathBuf};

use gui_1::tokens::{PAGE_PADDING, STATUS_BAR_HEIGHT, WINDOW_HEIGHT, WINDOW_WIDTH};
use gui_1::{Event, Headless, Key, Modifiers, MouseButton, Point, ThemeKind};
use json::Value;
use math::{Vector3, dot};
use mesh_modeler::camera::Viewpoint;
use mesh_modeler::modeler::{Command, Message, Modeler, PaintEdit};
use polygon_mesh::Edge;

fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("MeshModeler").join(test);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn modeler(test: &str) -> Headless<Modeler> {
    let mut app = Headless::new(Modeler::new(folder(test)));
    app.frames(2);
    app
}

fn screen(app: &Headless<Modeler>, point: Vector3) -> Point {
    app.program.camera.to_screen(point, app.program.view).0
}

// The starting cube's corners are at 1 and -1.
fn vertex_at(app: &Headless<Modeler>, position: Vector3) -> u32 {
    let mesh = &app.program.document.mesh;
    (0..mesh.positions.len() as u32).find(|vertex| mesh.position(*vertex) == position).unwrap()
}

fn state_at(app: &Headless<Modeler>, path: &[&str]) -> Value {
    let mut value = app.state();
    for part in path {
        value = value.get(part).unwrap_or_else(|| panic!("no {part} in the state")).clone();
    }
    value
}

fn number(app: &Headless<Modeler>, path: &[&str]) -> f64 {
    match state_at(app, path) {
        Value::Number(number) => number,
        other => panic!("{path:?} is {}", other.to_json()),
    }
}

fn text(app: &Headless<Modeler>, name: &str) -> Option<String> {
    match state_at(app, &[name]) {
        Value::String(text) => Some(text),
        _ => None,
    }
}

fn flag(app: &Headless<Modeler>, name: &str) -> bool {
    state_at(app, &[name]) == Value::Bool(true)
}

fn operation(app: &Headless<Modeler>, name: &str) -> Option<String> {
    match state_at(app, &["Operation"]).get(name) {
        Some(Value::String(text)) => Some(text.clone()),
        _ => None,
    }
}

#[test]
fn a_click_in_the_view_selects_the_face_under_it() {
    let mut app = modeler("ClickFace");
    let center = app.program.view.center();
    app.click_point(center);
    let selection = &app.program.document.selection;
    assert_eq!(selection.faces.len(), 1);
    // The camera starts on +Z's side.
    let face = *selection.faces.iter().next().unwrap();
    let normal = app.program.document.mesh.face_normal(face);
    assert!(normal[2] > 0.99, "{normal:?}");
    assert_eq!(selection.vertices.len(), 4);
    assert_eq!(app.program.document.undo_name(), Some("Select"));

    let corner = app.program.view.origin() + Point::new(20.0, 20.0);
    app.click_point(corner);
    assert!(app.program.document.selection.is_empty());
}

#[test]
fn a_press_in_the_view_selects_as_it_goes_down() {
    let mut app = modeler("PressFace");
    app.press_point(app.program.view.center());
    assert_eq!(app.program.document.selection.faces.len(), 1);
    assert_eq!(app.program.document.undo_name(), Some("Select"));
    app.release();
    assert_eq!(app.program.document.selection.faces.len(), 1);
    assert_eq!(app.program.document.undo_steps(), 1);
}

#[test]
fn a_press_that_becomes_a_box_takes_its_selection_back_and_is_one_step_with_it() {
    let mut app = modeler("PressThenBox");
    app.key(Key::DIGIT_1);
    app.key(Key::A).key_with(Modifiers::ALT, Key::A).key_with(Modifiers::CONTROL, Key::Z);
    assert_eq!(app.program.document.selection.vertices.len(), 8);
    let steps = app.program.document.undo_steps();
    let a = screen(&app, [1.0, 1.0, 1.0]);
    app.press_point(a);
    assert_eq!(app.program.document.selection.vertices.len(), 1);
    assert_eq!((app.program.document.undo_steps(), app.program.document.redo_name()), (steps + 1, None));
    app.move_point(a + Point::new(10.0, 10.0));
    assert!(app.program.editor.selecting_box.is_some());
    assert_eq!(app.program.document.selection.vertices.len(), 8);
    assert_eq!((app.program.document.undo_steps(), app.program.document.redo_name()), (steps, Some("Select none")));
    app.release();
    assert!(app.program.document.selection.vertices.len() <= 1);
    assert_eq!((app.program.document.undo_steps(), app.program.document.undo_name()), (steps + 1, Some("Select box")));
    app.key_with(Modifiers::CONTROL, Key::Z);
    assert_eq!(app.program.document.selection.vertices.len(), 8);
}

#[test]
fn withdrawing_a_step_puts_back_the_oldest_that_it_pushed_out_of_a_full_history() {
    use mesh_modeler::document::Document;
    use polygon_mesh::Selection;
    fn step(document: &mut Document, index: u32) {
        let before = document.snapshot();
        document.selection = Selection::from_vertices(&document.mesh, [index % 8]);
        assert!(document.commit(&format!("Step {index}"), before));
    }
    let mut document = Document::new();
    // 200 steps fill the history.
    for index in 0..200 {
        step(&mut document, index);
    }
    assert_eq!(document.undo_steps(), 200);
    step(&mut document, 200);
    assert_eq!(document.undo_steps(), 200);
    let version = document.version;
    assert!(document.withdraw(version));
    assert_eq!((document.undo_steps(), document.undo_name(), document.redo_name()), (200, Some("Step 199"), None));
    for _ in 0..200 {
        assert!(document.undo().is_some());
    }
    assert!(document.selection.is_empty());
    step(&mut document, 1);
    document.touch();
    let version = document.version;
    assert!(!document.withdraw(version - 1));
    assert!(!document.withdraw(version), "the touch isn't a step");
}

#[test]
fn shift_adds_to_the_selection_and_takes_away_from_it() {
    let mut app = modeler("ShiftClick");
    app.key(Key::DIGIT_1);
    assert_eq!(text(&app, "Mode").as_deref(), Some("Vertex"));
    let a = screen(&app, [1.0, 1.0, 1.0]);
    let b = screen(&app, [-1.0, 1.0, 1.0]);
    app.click_point(a);
    app.hold(Key::SHIFT).click_point(b).release_key(Key::SHIFT);
    assert_eq!(app.program.document.selection.vertices.len(), 2);
    app.hold(Key::SHIFT).click_point(a).release_key(Key::SHIFT);
    let selection: Vec<u32> = app.program.document.selection.vertices.iter().copied().collect();
    assert_eq!(selection, vec![vertex_at(&app, [-1.0, 1.0, 1.0])]);
}

#[test]
fn a_drag_selects_a_box_and_hidden_vertices_are_not_picked() {
    let mut app = modeler("Box");
    app.key(Key::DIGIT_1);
    let view = app.program.view;
    app.drag(view.origin() + Point::new(10.0, 10.0), Point::new(view.right() - 10.0, view.bottom() - 10.0), 4);
    assert_eq!(app.program.document.selection.vertices.len(), 8);
    assert_eq!(app.program.document.undo_name(), Some("Select box"));
    let corner = screen(&app, [1.0, 1.0, 1.0]);
    app.hold(Key::CONTROL);
    app.drag(corner - Point::new(15.0, 15.0), corner + Point::new(15.0, 15.0), 2);
    app.release_key(Key::CONTROL);
    assert_eq!(app.program.document.selection.vertices.len(), 7);

    app.key_with(Modifiers::ALT, Key::A);
    let back = screen(&app, [-1.0, -1.0, -1.0]);
    app.click_point(back);
    assert!(!app.program.document.selection.vertices.contains(&vertex_at(&app, [-1.0, -1.0, -1.0])));
    app.key_with(Modifiers::ALT, Key::Z);
    assert!(flag(&app, "XRay"));
    app.click_point(back);
    let picked: Vec<u32> = app.program.document.selection.vertices.iter().copied().collect();
    assert_eq!(picked, vec![vertex_at(&app, [-1.0, -1.0, -1.0])]);
}

#[test]
fn vertices_and_edges_on_a_face_that_recedes_are_picked_from_anywhere_near() {
    let mut app = modeler("PickReceding");
    app.key(Key::DIGIT_1);
    let corner = [-1.0, 1.0, -1.0];
    let below = screen(&app, corner) + Point::new(0.0, 6.0);
    // The pointer's ray hits the top face well in front of the corner, which
    // nothing hides.
    let (origin, direction) = app.program.camera.ray(below, app.program.view);
    let hit = app.program.scene.triangles.ray_cast(origin, direction).unwrap();
    let pixel = app.program.camera.pixel_size(app.program.view);
    assert!(hit.distance < math::dot(math::subtract(corner, origin), direction) - 3.0 * pixel);
    app.press_point(below);
    let picked: Vec<u32> = app.program.document.selection.vertices.iter().copied().collect();
    assert_eq!(picked, vec![vertex_at(&app, corner)]);
    app.release();

    app.key(Key::DIGIT_2);
    app.key_with(Modifiers::ALT, Key::A);
    app.press_point(screen(&app, [0.0, 1.0, -1.0]) + Point::new(0.0, 6.0));
    let picked: Vec<Edge> = app.program.document.selection.edges.iter().copied().collect();
    assert_eq!(picked, vec![Edge::new(vertex_at(&app, corner), vertex_at(&app, [1.0, 1.0, -1.0]))]);
    app.release();
}

#[test]
fn keys_select_all_none_and_the_inverse_in_each_mode() {
    let mut app = modeler("SelectKeys");
    app.key(Key::A);
    assert_eq!(app.program.document.selection.faces.len(), 6);
    app.key_with(Modifiers::ALT, Key::A);
    assert!(app.program.document.selection.is_empty());
    app.click_point(app.program.view.center());
    app.key_with(Modifiers::CONTROL, Key::I);
    assert_eq!(app.program.document.selection.faces.len(), 5);
    // Edge mode keeps the faces' edges, which are all of the cube's, so every
    // face is selected, as in Blender.
    app.key(Key::DIGIT_2);
    assert_eq!(app.program.document.selection.edges.len(), 12);
    assert_eq!(app.program.document.selection.faces.len(), 6);
}

#[test]
fn a_modal_edit_is_applied_once_for_a_pointer_however_many_steps_a_frame_has() {
    let mut app = modeler("MoveSteps");
    app.key(Key::A);
    let start = app.program.view.center() + Point::new(-200.0, 100.0);
    app.move_point(start);
    app.key(Key::G);
    app.move_point(start + Point::new(50.0, 0.0));
    let version = app.program.document.version;
    app.send(&vec![Event::KeyReleased(Key::F11); 5]);
    assert_eq!(app.program.document.version, version);
    app.move_point(start + Point::new(80.0, 0.0));
    assert!(app.program.document.version > version);
}

#[test]
fn g_moves_the_selection_along_an_axis_and_esc_takes_it_back() {
    let mut app = modeler("Move");
    app.key(Key::A);
    let before = app.program.document.mesh.positions.clone();
    let start = app.program.view.center() + Point::new(-200.0, 100.0);
    app.move_point(start);
    app.key(Key::G);
    app.key(Key::X);
    app.move_point(start + Point::new(120.0, 40.0));
    assert_eq!(operation(&app, "Kind").as_deref(), Some("Move"));
    assert_eq!(operation(&app, "Axis").as_deref(), Some("X"));
    let moved = app.program.document.mesh.positions.clone();
    for (old, new) in before.iter().zip(&moved) {
        assert!(new[0] > old[0] + 0.1, "{old:?} {new:?}");
        assert_eq!((new[1], new[2]), (old[1], old[2]));
    }
    let steps = app.program.document.undo_steps();
    app.key(Key::ESCAPE);
    assert_eq!(app.program.document.mesh.positions, before);
    assert_eq!(app.program.document.undo_steps(), steps);
    assert!(app.program.editor.operation.is_none());

    app.key(Key::G);
    app.key(Key::Y);
    app.move_point(start + Point::new(0.0, -80.0));
    app.click_point(start + Point::new(0.0, -80.0));
    let raised = app.program.document.mesh.positions.clone();
    assert!(raised.iter().zip(&before).all(|(new, old)| new[1] > old[1] && new[0] == old[0]));
    assert_eq!(app.program.document.undo_name(), Some("Move"));
    app.key_with(Modifiers::CONTROL, Key::Z);
    assert_eq!(app.program.document.mesh.positions, before);
    app.key_with(Modifiers::CONTROL, Key::Y);
    assert_eq!(app.program.document.mesh.positions, raised);
    assert_eq!(app.program.document.selection.faces.len(), 6);
}

#[test]
fn a_modal_edit_s_keys_change_the_mesh_on_their_own_frame() {
    let mut app = modeler("ModalKeysFrame");
    app.key(Key::A);
    let before = app.program.document.mesh.positions.clone();
    let start = app.program.view.center() + Point::new(-200.0, 100.0);
    app.move_point(start);
    app.key(Key::G);
    app.move_point(start + Point::new(120.0, 40.0));
    let free = app.program.document.mesh.positions.clone();
    assert!(free.iter().zip(&before).all(|(new, old)| new[1] != old[1]), "it moved freely, up the screen too");
    app.hold(Key::X);
    assert_eq!(operation(&app, "Axis").as_deref(), Some("X"));
    for (old, new) in before.iter().zip(&app.program.document.mesh.positions) {
        assert!(new[0] > old[0] + 0.1, "{old:?} {new:?}");
        assert_eq!((new[1], new[2]), (old[1], old[2]));
    }
    app.release_key(Key::X);
    app.hold(Key::X);
    assert_eq!(operation(&app, "Axis").as_deref(), Some("Free"));
    assert_eq!(app.program.document.mesh.positions, free);
    app.release_key(Key::X);
    app.key(Key::ESCAPE);

    app.key_with(Modifiers::ALT, Key::A);
    app.click_point(app.program.view.center());
    app.move_point(app.program.view.center() + Point::new(150.0, 0.0));
    app.hold(Key::I);
    assert_eq!(operation(&app, "Kind").as_deref(), Some("Inset"));
    assert_eq!(app.program.document.mesh.faces.len(), 10);
    assert_eq!(number(&app, &["Mesh", "Faces"]), 10.0);
    app.release_key(Key::I);
}

#[test]
fn ctrl_snaps_a_rotation_to_15_degrees() {
    let mut app = modeler("Rotate");
    app.key(Key::A);
    let center = app.program.view.center();
    app.move_point(center + Point::new(200.0, 0.0));
    app.key(Key::R);
    app.key(Key::Y);
    app.hold(Key::CONTROL);
    let angle = 40f32.to_radians();
    app.move_point(center + Point::new(200.0 * angle.cos(), -200.0 * angle.sin()));
    assert_eq!(operation(&app, "Amount").as_deref(), Some("45.0°"));
    app.key(Key::ENTER);
    app.release_key(Key::CONTROL);
    assert_eq!(app.program.document.undo_name(), Some("Rotate"));
    for position in &app.program.document.mesh.positions {
        let radius = (position[0] * position[0] + position[2] * position[2]).sqrt();
        assert!((radius - 2f32.sqrt()).abs() < 1e-4, "{position:?}");
        assert!((position[1].abs() - 1.0).abs() < 1e-5);
    }
}

#[test]
fn a_modal_edit_that_starts_on_its_pivot_starts_with_no_change() {
    let mut app = modeler("StartOnPivot");
    app.key(Key::A);
    let before = app.program.document.mesh.clone();
    let center = app.program.view.center();
    assert_eq!(screen(&app, [0.0; 3]), center);
    app.move_point(center);
    for key in [Key::S, Key::R] {
        app.key(key).frame();
        assert_eq!(app.program.document.mesh, before, "{key:?}");
        app.key(Key::ESCAPE);
    }
    app.key(Key::S);
    app.move_point(center + Point::new(50.0, 0.0));
    assert_eq!(operation(&app, "Amount").as_deref(), Some("1.500"));
    app.key(Key::ESCAPE);
    assert_eq!(app.program.document.mesh, before);

    app.key_with(Modifiers::ALT, Key::A);
    app.click_point(center);
    let face = *app.program.document.selection.faces.iter().next().unwrap();
    app.move_point(screen(&app, app.program.document.mesh.face_center(face)));
    app.key(Key::I).frame();
    let face = *app.program.document.selection.faces.iter().next().unwrap();
    assert_eq!(operation(&app, "Amount").as_deref(), Some("0.000"));
    assert!((app.program.document.mesh.face_area(face) - 4.0).abs() < 1e-4, "{}", app.program.document.mesh.face_area(face));
}

#[test]
fn n_scales_along_the_normal_and_an_inset_has_no_axis() {
    let mut app = modeler("NormalScale");
    // The +Z and +X faces.
    app.click_point(screen(&app, [0.0, 0.0, 1.0]));
    let side = screen(&app, [1.0, 0.0, 0.0]);
    app.hold(Key::SHIFT).click_point(side).release_key(Key::SHIFT);
    assert_eq!(app.program.document.selection.faces.len(), 2);
    let before = app.program.document.mesh.clone();
    let pivot = [1.0 / 3.0, 0.0, 1.0 / 3.0];
    app.move_point(screen(&app, pivot) + Point::new(100.0, 0.0));
    app.key(Key::S).key(Key::N);
    app.move_point(screen(&app, pivot) + Point::new(200.0, 0.0));
    assert_eq!(operation(&app, "Axis").as_deref(), Some("Normal"));
    assert_eq!(operation(&app, "Amount").as_deref(), Some("2.000"));
    let selected = &app.program.document.selection.vertices;
    let along = |p: Vector3| (p[0] - pivot[0]) + (p[2] - pivot[2]);
    for (vertex, (old, new)) in before.positions.iter().zip(&app.program.document.mesh.positions).enumerate() {
        if selected.contains(&(vertex as u32)) {
            assert!((along(*new) - 2.0 * along(*old)).abs() < 1e-3, "{old:?} {new:?}");
            assert!(((new[0] - new[2]) - (old[0] - old[2])).abs() < 1e-5, "{old:?} {new:?}");
            assert_eq!(new[1], old[1]);
        } else {
            assert_eq!(new, old);
        }
    }
    app.key(Key::ESCAPE);
    assert_eq!(app.program.document.mesh, before);

    app.key(Key::I);
    app.move_point(screen(&app, pivot) + Point::new(50.0, 0.0));
    let inset = app.program.document.mesh.clone();
    let amount = operation(&app, "Amount");
    for key in [Key::X, Key::N] {
        app.key(key);
        assert_eq!(operation(&app, "Axis").as_deref(), Some("Free"));
        assert_eq!(operation(&app, "Amount"), amount);
        assert_eq!(app.program.document.mesh, inset);
    }
}

#[test]
fn e_extrudes_the_selected_face_along_its_normal() {
    let mut app = modeler("Extrude");
    let center = app.program.view.center();
    app.click_point(center);
    let face = *app.program.document.selection.faces.iter().next().unwrap();
    assert!(app.program.document.mesh.face_normal(face)[2] > 0.99);
    app.key(Key::E);
    assert_eq!(operation(&app, "Axis").as_deref(), Some("Normal"));
    let tip = screen(&app, [0.0, 0.0, 2.0]);
    let base = screen(&app, [0.0, 0.0, 1.0]);
    app.move_point(center + (tip - base));
    app.click_point(center + (tip - base));
    let mesh = &app.program.document.mesh;
    assert_eq!((mesh.positions.len(), mesh.faces.len()), (12, 10));
    assert!(mesh.validate().is_ok());
    let selected: Vec<usize> = app.program.document.selection.faces.iter().copied().collect();
    assert_eq!(selected.len(), 1);
    let moved = mesh.face_center(selected[0]);
    assert!((moved[2] - 2.0).abs() < 0.05, "{moved:?}");
    assert_eq!(app.program.document.undo_name(), Some("Extrude"));
    app.key_with(Modifiers::CONTROL, Key::Z);
    assert_eq!(app.program.document.mesh.faces.len(), 6);
}

#[test]
fn a_right_click_cancels_an_extrusion_whole() {
    let mut app = modeler("CancelExtrude");
    app.click_point(app.program.view.center());
    let before = app.program.document.mesh.clone();
    app.key(Key::E);
    app.move_point(app.program.view.center() + Point::new(-60.0, 60.0));
    assert_eq!(app.program.document.mesh.faces.len(), 10);
    let pointer = app.pointer();
    app.press_button(pointer, MouseButton::Right).release_button(MouseButton::Right);
    assert_eq!(app.program.document.mesh, before);
    assert!(app.program.editor.operation.is_none());
    assert!(text(&app, "Prompt").is_none());
}

#[test]
fn i_insets_the_selected_faces() {
    let mut app = modeler("Inset");
    let center = app.program.view.center();
    app.click_point(center);
    app.move_point(center + Point::new(150.0, 0.0));
    app.key(Key::I);
    app.move_point(center + Point::new(100.0, 0.0));
    app.key(Key::ENTER);
    let mesh = &app.program.document.mesh;
    assert_eq!(mesh.faces.len(), 10);
    assert!(mesh.validate().is_ok());
    assert_eq!(app.program.document.undo_name(), Some("Inset"));
    let face = *app.program.document.selection.faces.iter().next().unwrap();
    assert!(mesh.face_area(face) < 4.0 && mesh.face_area(face) > 0.5, "{}", mesh.face_area(face));
}

#[test]
fn ctrl_r_cuts_the_loop_under_the_pointer() {
    let mut app = modeler("LoopCut");
    app.key_with(Modifiers::CONTROL, Key::R);
    assert_eq!(text(&app, "Tool").as_deref(), Some("Loop cut"));
    let middle = screen(&app, [1.0, 0.0, 1.0]);
    app.move_point(middle);
    assert_eq!(number(&app, &["LoopPreviewEdges"]), 4.0);
    app.press_point(middle);
    let mesh = &app.program.document.mesh;
    assert_eq!((mesh.positions.len(), mesh.faces.len()), (12, 10));
    assert!(mesh.validate().is_ok());
    assert_eq!(app.program.document.selection.edges.len(), 4);
    assert!(app.program.document.selection.vertices.iter().all(|vertex| mesh.position(*vertex)[1].abs() < 1e-5));
    assert_eq!(text(&app, "Mode").as_deref(), Some("Edge"));
    app.release();
    app.key(Key::ESCAPE);
    assert_eq!(text(&app, "Tool").as_deref(), Some("Select"));
}

#[test]
fn what_s_under_the_pointer_is_of_the_mesh_as_the_frame_s_edits_leave_it() {
    let mut app = modeler("HoverAfterEdits");
    app.click_point(app.program.view.center());
    let front = *app.program.document.selection.faces.iter().next().unwrap();
    app.move_point(screen(&app, [1.0, 0.0, 0.0]));
    let hovered = |app: &Headless<Modeler>| match app.program.editor.hover {
        Some(mesh_modeler::editing::Element::Face(face)) => face,
        other => panic!("{other:?}"),
    };
    // Deleting the front face must renumber the one under the pointer.
    assert!(hovered(&app) > front);
    app.hold(Key::X);
    assert_eq!(app.program.document.mesh.faces.len(), 5);
    let face = hovered(&app);
    assert!(app.program.document.mesh.face_normal(face)[0] > 0.99, "face {face}");
    assert_eq!(text(&app, "Hover"), Some(format!("Face {face}")));
    app.release_key(Key::X);

    app.key_with(Modifiers::CONTROL, Key::Z);
    app.key_with(Modifiers::CONTROL, Key::R);
    let middle = screen(&app, [1.0, 0.0, 1.0]);
    app.move_point(middle);
    app.press_point(middle);
    assert_eq!(app.program.document.mesh.faces.len(), 10);
    let previewed = number(&app, &["LoopPreviewEdges"]);
    assert!(previewed > 0.0);
    app.release();
    assert_eq!(number(&app, &["LoopPreviewEdges"]), previewed);
}

#[test]
fn alt_click_selects_an_edge_loop() {
    let mut app = modeler("AltLoop");
    app.key_with(Modifiers::CONTROL, Key::R);
    app.click_point(screen(&app, [1.0, 0.0, 1.0]));
    app.key(Key::ESCAPE);
    app.key(Key::DIGIT_2);
    app.key_with(Modifiers::ALT, Key::A);
    let point = screen(&app, [1.0, 0.0, 0.0]);
    app.hold(Key::ALT).click_point(point).release_key(Key::ALT);
    let selection = &app.program.document.selection;
    assert_eq!(selection.edges.len(), 4, "{:?}", selection.edges);
    assert_eq!(app.program.document.undo_name(), Some("Select loop"));
}

// The two edges are as near the pointer on screen.
#[test]
fn alt_click_picks_the_edge_in_front_of_the_one_that_it_hides() {
    let mut app = modeler("AltFront");
    app.key(Key::DIGIT_2);
    app.send_message(Message::Command(Command::View(Viewpoint::Front)));
    let point = screen(&app, [0.0, 1.0, 0.0]);
    app.hold(Key::ALT).click_point(point).release_key(Key::ALT);
    let (_, toward) = app.program.camera.ray(point, app.program.view);
    let (mesh, selection) = (&app.program.document.mesh, &app.program.document.selection);
    assert!(!selection.edges.is_empty());
    for vertex in &selection.vertices {
        assert!(dot(mesh.position(*vertex), toward) < 0.0, "{:?} is behind the cube", mesh.position(*vertex));
    }
}

#[test]
fn a_modal_edit_that_begins_during_a_box_drag_lets_go_of_the_box() {
    let mut app = modeler("BoxThenMove");
    app.click("View");
    assert_eq!(app.program.document.selection.faces.len(), 1);
    let view = app.target("View");
    let corner = Point::new(view.x + 20.0, view.y + 20.0);
    app.press_point(corner).move_point(corner + Point::new(30.0, 30.0));
    assert!(app.program.editor.selecting_box.is_some());
    app.send(&[Event::KeyPressed(Key::G)]);
    assert!(app.program.editor.operation.is_some() && app.program.editor.selecting_box.is_none());
    app.send(&[Event::KeyReleased(Key::G)]).release().key(Key::ESCAPE);
    assert!(app.program.editor.operation.is_none() && app.program.editor.selecting_box.is_none());
    assert_eq!(app.program.document.selection.faces.len(), 1);
}

#[test]
fn delete_needs_an_element_of_its_mode_selected() {
    let mut app = modeler("MergeThenDelete");
    app.click("View").key(Key::M);
    let selection = &app.program.document.selection;
    assert_eq!((selection.vertices.len(), selection.faces.len()), (1, 0));
    let steps = app.program.document.undo_steps();
    assert!(!app.program.can(Command::Delete));
    app.key(Key::X);
    assert_eq!((app.program.document.undo_steps(), app.program.document.undo_name()), (steps, Some("Merge at center")));
    app.key(Key::DIGIT_1);
    assert!(app.program.can(Command::Delete));
    app.key(Key::X);
    assert_eq!(app.program.document.undo_name(), Some("Delete"));
}

#[test]
fn the_paint_tool_paints_the_faces_it_drags_over() {
    let mut app = modeler("PaintTool");
    app.click("Paints/1");
    assert_eq!(number(&app, &["ActivePaint"]), 1.0);
    app.key(Key::P);
    let front = screen(&app, [0.0, 0.0, 1.0]);
    let right = screen(&app, [1.0, 0.0, 0.0]);
    app.drag(front, right, 6);
    let painted: Vec<usize> = (0..6).filter(|face| app.program.document.mesh.faces[*face].material == 1).collect();
    assert_eq!(painted.len(), 2, "{painted:?}");
    assert_eq!(app.program.document.undo_name(), Some("Paint"));
    app.key_with(Modifiers::CONTROL, Key::Z);
    assert!(app.program.document.mesh.faces.iter().all(|face| face.material == 0));
}

#[test]
fn the_paint_button_paints_the_selected_faces_with_the_paint_picked() {
    let mut app = modeler("PaintButton");
    app.key(Key::A);
    assert!(!app.is_enabled("Remove paint") || app.program.document.paints.len() > 1);
    app.click("Paints/3");
    app.click("Paint selected faces");
    assert!(app.program.document.mesh.faces.iter().all(|face| face.material == 3));
    app.click("Remove paint");
    assert_eq!(app.program.document.paints.len(), 3);
    assert!(app.program.document.mesh.faces.iter().all(|face| face.material == 0));
    app.click("Add paint");
    assert_eq!(app.program.document.paints.len(), 4);
    assert_eq!(app.program.editor.active_paint, 3);
}

#[test]
fn an_undo_or_a_redo_that_takes_the_paint_picked_away_picks_one_that_s_there_for_its_frame_s_next_message() {
    let mut app = modeler("UndoThenPaint");
    let paints_are_there = |app: &Headless<Modeler>| {
        let count = app.program.document.paints.len() as u32;
        app.program.document.mesh.faces.iter().all(|face| face.material < count)
    };
    app.key(Key::A);
    app.click("Add paint");
    assert_eq!((app.program.document.paints.len(), app.program.editor.active_paint), (5, 4));
    app.queue_message(Message::Command(Command::Undo));
    app.queue_message(Message::Command(Command::AssignPaint));
    app.frame();
    assert_eq!((app.program.document.paints.len(), app.program.editor.active_paint), (4, 3));
    assert!(paints_are_there(&app));
    assert!(app.program.document.mesh.faces.iter().all(|face| face.material == 3));

    app.click("Remove paint");
    app.key_with(Modifiers::CONTROL, Key::Z);
    app.click("Paints/3");
    assert_eq!((app.program.document.paints.len(), app.program.editor.active_paint), (4, 3));
    app.queue_message(Message::Command(Command::Redo));
    app.queue_message(Message::Command(Command::AssignPaint));
    app.frame();
    assert_eq!((app.program.document.paints.len(), app.program.editor.active_paint), (3, 2));
    assert!(paints_are_there(&app));
}

#[test]
fn an_edit_of_the_paint_picked_after_an_undo_in_its_frame_edits_a_paint_that_s_there() {
    let mut app = modeler("UndoThenRename");
    app.click("Add paint");
    assert_eq!((app.program.document.paints.len(), app.program.editor.active_paint), (5, 4));
    app.queue_message(Message::Command(Command::Undo));
    app.queue_message(Message::Paint(PaintEdit::Name("Renamed".to_string())));
    app.frame();
    assert_eq!((app.program.document.paints.len(), app.program.editor.active_paint), (4, 3));
    assert_eq!(app.program.document.paints[3].name, "Renamed");
}

#[test]
fn a_pick_of_a_paint_that_an_undo_took_away_in_its_frame_picks_one_that_s_there() {
    let mut app = modeler("UndoThenPick");
    app.click("Add paint");
    app.queue_message(Message::Command(Command::Undo));
    app.queue_message(Message::PickPaint(4));
    app.queue_message(Message::Paint(PaintEdit::Name("Picked".to_string())));
    app.frame();
    assert_eq!((app.program.document.paints.len(), app.program.editor.active_paint), (4, 3));
    assert_eq!(app.program.document.paints[3].name, "Picked");
}

#[test]
fn a_paint_s_color_and_settings_change_in_one_step_each() {
    let mut app = modeler("PaintSettings");
    let steps = app.program.document.undo_steps();
    let rail = app.target("Paint/Shift");
    app.drag(Point::new(rail.x + 20.0, rail.bottom() - 10.0), Point::new(rail.center().x, rail.bottom() - 10.0), 4);
    assert!(app.program.document.paints[0].parameters.shift > 0.1);
    assert_eq!(app.program.document.undo_steps(), steps + 1, "the drag is a step on the frame that lets go");
    assert_eq!(app.program.document.undo_name(), Some("Edit paint"));
    app.key_with(Modifiers::CONTROL, Key::Z);
    assert_eq!(app.program.document.paints[0].parameters.shift, 0.0);
}

#[test]
fn a_paint_s_edit_that_nothing_holds_is_a_step_on_its_own_frame() {
    let mut app = modeler("PaintWheel");
    let steps = app.program.document.undo_steps();
    assert!(!app.program.document.dirty);
    let brightness = app.program.document.paints[0].parameters.brightness;
    app.scroll("Paint/Brightness", -1.0);
    assert_ne!(app.program.document.paints[0].parameters.brightness, brightness);
    assert!(app.program.paint_edit.is_none() && app.program.document.dirty);
    assert_eq!((app.program.document.undo_steps(), app.program.document.undo_name()), (steps + 1, Some("Edit paint")));
    assert!(app.program.can(Command::Undo));
}

#[test]
fn shift_e_creases_the_selected_edges_and_the_surface_keeps_them() {
    let mut app = modeler("Crease");
    app.key(Key::DIGIT_2);
    app.click_point(screen(&app, [1.0, 0.0, 1.0]));
    assert_eq!(app.program.document.selection.edges.len(), 1);
    let edge = *app.program.document.selection.edges.iter().next().unwrap();
    let expected = Edge::new(vertex_at(&app, [1.0, 1.0, 1.0]), vertex_at(&app, [1.0, -1.0, 1.0]));
    assert_eq!(edge, expected);
    app.key_with(Modifiers::SHIFT, Key::E);
    assert_eq!(app.program.document.mesh.crease(edge), 1.0);
    app.key_with(Modifiers::ALT, Key::E);
    assert_eq!(app.program.document.mesh.crease(edge), 0.0);
}

#[test]
fn ctrl_and_a_digit_subdivide_the_view_s_surface() {
    let mut app = modeler("Subdivision");
    app.key_with(Modifiers::CONTROL, Key::DIGIT_2);
    assert_eq!(number(&app, &["Subdivision"]), 2.0);
    assert_eq!(number(&app, &["SurfaceFaces"]), 96.0);
    app.click_point(app.program.view.center());
    assert_eq!(app.program.document.selection.faces.len(), 1);
    assert_eq!(app.program.document.mesh.faces.len(), 6);
    // The surface hides the cage's corner behind it.
    app.key(Key::DIGIT_1);
    let back = vertex_at(&app, [-1.0, -1.0, -1.0]);
    app.click_point(screen(&app, [-1.0, -1.0, -1.0]));
    assert!(app.program.document.selection.is_empty());
    app.click_point(screen(&app, [1.0, 1.0, 1.0]));
    let picked: Vec<u32> = app.program.document.selection.vertices.iter().copied().collect();
    assert_eq!(picked, vec![vertex_at(&app, [1.0, 1.0, 1.0])]);
    app.key_with(Modifiers::ALT, Key::Z);
    app.click_point(screen(&app, [-1.0, -1.0, -1.0]));
    let picked: Vec<u32> = app.program.document.selection.vertices.iter().copied().collect();
    assert_eq!(picked, vec![back]);
    app.key_with(Modifiers::ALT, Key::Z);
    app.key(Key::DIGIT_3);
    app.key_with(Modifiers::CONTROL, Key::DIGIT_0);
    assert_eq!(number(&app, &["SurfaceFaces"]), 6.0);
}

#[test]
fn delete_and_merge_change_the_mesh_and_say_what_s_missing() {
    let mut app = modeler("Delete");
    app.key(Key::X);
    assert!(text(&app, "EditorMessage").unwrap().contains("selection"));
    app.click_point(app.program.view.center());
    app.key(Key::X);
    assert_eq!(app.program.document.mesh.faces.len(), 5);
    assert!(text(&app, "EditorMessage").is_none());
    app.key(Key::DIGIT_1);
    app.key(Key::A);
    app.key(Key::M);
    assert_eq!(app.program.document.mesh.positions.len(), 1);
}

#[test]
fn the_middle_button_orbits_and_the_wheel_zooms() {
    let mut app = modeler("Camera");
    let center = app.program.view.center();
    let yaw = app.program.camera.yaw;
    app.drag_button(center, center + Point::new(100.0, 0.0), 4, MouseButton::Middle);
    assert!(app.program.camera.yaw < yaw);
    assert!(app.program.document.selection.is_empty());
    let height = app.program.camera.height;
    app.scroll_point(center, 2.0);
    assert!(app.program.camera.height < height);
    app.key(Key::HOME);
    assert!(app.program.camera.height > 3.0);
}

#[test]
fn menus_run_commands() {
    let mut app = modeler("Menus");
    app.click("Menu/Mesh");
    app.move_to("Menu/Mesh/Menu/Add");
    app.click("Menu/Mesh/Menu/Add/Menu/Torus");
    assert_eq!(app.program.document.mesh.faces.len(), 6 + 24 * 12);
    assert_eq!(app.program.document.selection.faces.len(), 24 * 12);
    assert_eq!(app.program.document.undo_name(), Some("Add Torus"));
    app.click("Menu/View");
    app.click("Menu/View/Menu/Unlit shader");
    assert_eq!(text(&app, "Shader").as_deref(), Some("Unlit"));
}

#[test]
fn the_view_menu_has_no_vertical_sync() {
    let mut app = modeler("ViewMenu");
    app.click("Menu/View");
    assert!(app.has_target("Menu/View/Menu/Dark theme"));
    assert!(!app.has_target("Menu/View/Menu/VSync"));
}

#[test]
fn f9_and_the_view_menu_switch_the_theme_once() {
    let mut app = modeler("Theme");
    assert_eq!(app.ui.theme().kind, ThemeKind::Light);
    app.key(Key::F9);
    assert_eq!(app.ui.theme().kind, ThemeKind::Dark);
    app.click("Menu/View");
    app.click("Menu/View/Menu/Dark theme");
    assert_eq!(app.ui.theme().kind, ThemeKind::Light);
}

#[test]
fn the_cards_fit_in_the_window() {
    let app = modeler("Fit");
    assert_eq!(app.size().height, WINDOW_HEIGHT);
    let bottom = WINDOW_HEIGHT - STATUS_BAR_HEIGHT - PAGE_PADDING;
    for name in ["Paint/Light", "Clear crease", "AddPrimitive", "Grid"] {
        assert!(app.target(name).bottom() <= bottom, "{name} at {:?} is below {bottom}", app.target(name));
    }
    let view = app.target("View");
    assert!(view.bottom() <= bottom && view.bottom() > bottom - 40.0, "{view:?}");
    assert!(view.right() < WINDOW_WIDTH - 400.0);
}

#[test]
fn benchmark_hover_over_a_subdivided_mesh() {
    let mut app = modeler("HoverBenchmark");
    app.program.levels = 4;
    app.frames(2);
    assert!(app.program.scene.triangles.indices.len() >= 6 * 256 * 2 * 3, "{} indices", app.program.scene.triangles.indices.len());
    app.move_to("View");
    let start = std::time::Instant::now();
    app.frames(30);
    let per_frame = start.elapsed().as_secs_f64() * 1000.0 / 30.0;
    eprintln!("A frame with the pointer over the subdivided cube takes {per_frame:.3} ms to build");
    assert!(matches!(app.program.editor.hover, Some(mesh_modeler::editing::Element::Face(_))), "{:?}", app.program.editor.hover);
}
