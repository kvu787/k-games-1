// What the keys and the pointer do in the modeler, as in Blender's edit mode.

use gui_1::{Key, MouseButton, Shortcut, Ui, ViewInput};

use crate::editing::{Axis, Drawn, Element, Tool};
use crate::modeler::{COMMANDS, Command, Message, Modeler};

pub fn messages(modeler: &Modeler, ui: &Ui) -> Vec<Message> {
    let mut messages = Vec::new();
    if modeler.editor.operation.is_some() {
        for (key, axis) in [(Key::X, Axis::X), (Key::Y, Axis::Y), (Key::Z, Axis::Z), (Key::N, Axis::Normal)] {
            if ui.key_pressed(key) {
                messages.push(Message::Constrain(axis));
            }
        }
        if ui.key_pressed(Key::ENTER) {
            messages.push(Message::ConfirmOperation);
        }
        if ui.key_pressed(Key::ESCAPE) {
            messages.push(Message::CancelOperation);
        }
    } else if modeler.prompt.is_none() && !ui.any_popup() && !ui.modal() {
        let modifiers = ui.input().modifiers();
        for (command, _, shortcuts) in COMMANDS {
            if *command == Command::ToggleTheme {
                continue;
            }
            for text in *shortcuts {
                if let Some(shortcut) = Shortcut::parse(text)
                    && shortcut.modifiers == modifiers
                    && ui.key_pressed(shortcut.key)
                {
                    messages.push(Message::Command(*command));
                }
            }
        }
        if ui.key_pressed(Key::ESCAPE) && modeler.editor.tool != Tool::Select {
            messages.push(Message::Command(Command::SelectTool));
        }
    }
    messages.push(Message::Prepare);
    messages
}

pub fn view(modeler: &mut Modeler, input: ViewInput) {
    let view = modeler.view;
    let modifiers = input.modifiers;
    let pointer = input.pointer;

    if input.holding(MouseButton::Middle) {
        if modifiers.shift {
            modeler.camera.pan(input.drag_delta, view);
        } else {
            modeler.camera.orbit(input.drag_delta);
        }
    }
    if input.wheel.y != 0.0
        && let Some(at) = pointer
    {
        modeler.camera.zoom(input.wheel.y, at, view);
    }
    let inside = pointer.filter(|point| view.contains(*point) && (input.hovered || input.held));
    modeler.editor.pointer = inside;
    if modeler.editor.operation.is_some() {
        return;
    }

    let see_through = modeler.xray;
    let drawn = Drawn {
        surface: modeler.surface.as_ref(),
        triangles: &modeler.scene.triangles,
    };
    match modeler.editor.tool {
        Tool::Select => {
            if input.pressed
                && let Some(point) = pointer
            {
                let stepped = if modifiers.alt {
                    match modeler.editor.nearest_edge(&modeler.document, &modeler.camera, view, point, see_through, drawn) {
                        Some((edge, _)) => modeler.editor.select_loop(&mut modeler.document, edge, modifiers.shift),
                        None => false,
                    }
                } else {
                    let element = inside.and_then(|point| modeler.editor.pick(&modeler.document, &modeler.camera, view, point, see_through, drawn));
                    modeler.editor.click(&mut modeler.document, element, modifiers.shift)
                };
                modeler.editor.press(point, stepped.then_some(modeler.document.version));
            }
            if input.holding(MouseButton::Left)
                && let Some(point) = pointer
            {
                modeler.editor.drag(&mut modeler.document, point);
            }
            if input.released
                && let Some(corners) = modeler.editor.release()
            {
                modeler.editor.select_box(&mut modeler.document, &modeler.camera, view, corners, modifiers.shift, modifiers.control);
            }
        }
        Tool::Paint => {
            if input.holding(MouseButton::Left) {
                let face = inside.and_then(|point| face_at(modeler, point, drawn));
                modeler.editor.paint_at(&mut modeler.document, face);
            }
            if input.released {
                modeler.editor.end_paint(&mut modeler.document);
            }
        }
        Tool::LoopCut => {
            if input.pressed
                && let Some((edge, fraction)) = inside.and_then(|point| modeler.editor.nearest_edge(&modeler.document, &modeler.camera, view, point, see_through, drawn))
            {
                modeler.editor.loop_cut(&mut modeler.document, edge, fraction);
            }
        }
    }
}

// Runs once the step's edits are done, as they can change what's under the
// pointer.
pub fn hover(modeler: &mut Modeler) {
    modeler.editor.hover = None;
    modeler.editor.loop_preview = None;
    let Some(point) = modeler.editor.pointer.filter(|_| modeler.editor.operation.is_none()) else {
        return;
    };
    let view = modeler.view;
    let drawn = Drawn {
        surface: modeler.surface.as_ref(),
        triangles: &modeler.scene.triangles,
    };
    match modeler.editor.tool {
        Tool::Select => {
            if !modeler.editor.pressing() || modeler.editor.selecting_box.is_none() {
                modeler.editor.hover = modeler.editor.pick(&modeler.document, &modeler.camera, view, point, modeler.xray, drawn);
            }
        }
        Tool::Paint => modeler.editor.hover = face_at(modeler, point, drawn).map(Element::Face),
        Tool::LoopCut => modeler.editor.loop_preview = modeler.editor.nearest_edge(&modeler.document, &modeler.camera, view, point, modeler.xray, drawn),
    }
}

fn face_at(modeler: &Modeler, point: gui_1::Point, drawn: Drawn) -> Option<usize> {
    let (origin, direction) = modeler.camera.ray(point, modeler.view);
    drawn.hit(origin, direction).map(|hit| hit.face)
}

pub fn operation(modeler: &mut Modeler, input: ViewInput) {
    if modeler.editor.operation.is_none() {
        return;
    }
    if let Some(pointer) = input.pointer {
        let snap = input.modifiers.control;
        modeler.editor.update(&mut modeler.document, pointer, snap, &modeler.camera, modeler.view);
    }
    if input.pressed {
        modeler.editor.confirm(&mut modeler.document);
    } else if input.secondary_pressed {
        modeler.editor.cancel(&mut modeler.document);
    }
}
