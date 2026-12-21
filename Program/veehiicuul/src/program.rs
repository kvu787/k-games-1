// The tabs, undo, saving, and Play's card.
//
// Each step of a frame's input ends with a Tick, then a Prepare, so that the
// frame draws what the step's other messages made.

use std::path::{Path, PathBuf};

use gui_1::graphics::{Frame, Gpu};
use gui_1::tokens::{
    APP_BAR_HEIGHT, BODY, BODY_STRONG, CAPTION, CARD_PADDING, SPACE_L, SPACE_M, SPACE_S, SPACE_XL, SPACE_XS, SPACE_XXL,
};
use gui_1::{
    AppBar, Button, Card, CheckBox, ComboBox, Context, Divider, Field, Icon, InfoBar, Insets, KEYCAP_HEIGHT, Key, Keycaps, Modifiers,
    MouseButton, Point, Program, Rect, SelectorBar, Severity, Startup, Status, Text, Tree, Ui, View, ViewInput,
};
use json::Value;

use crate::camera::Eye;
use crate::controls::Controls;
use crate::document::Document;
use crate::drawing::{Drawing, Ground, Instance, View as Scene3d};
use crate::editing::{self, GroundView, Viewport};
use crate::files::{self, srgb};
use crate::game::Game;
use crate::scene::Scene;
use crate::scene_editor::{SceneEditor, SceneMsg};
use crate::settings::GameSettings;
use crate::terrain_editor::{TerrainEditor, TerrainMsg};
use crate::track_editor::{TrackEditor, TrackMsg};
use crate::vehicle_editor::{SHOWN_HEADING, VehicleEditor, VehicleMsg};
use crate::{FOLDER, NAME};

pub const MODES: [&str; 5] = ["Play", "Scene", "Terrain", "Track", "Vehicles"];
pub const PLAY: usize = 0;
pub const SCENE: usize = 1;
pub const TERRAIN: usize = 2;
pub const TRACK: usize = 3;
pub const VEHICLES: usize = 4;
const HISTORY: usize = 200;
const SCENE_WIDTH: f32 = 200.0;

#[derive(Clone, Debug)]
pub enum Message {
    Mode(usize),
    Save,
    Undo,
    Redo,
    NewScene,
    GoScene(usize),
    GameAngle(bool),
    // `space` is whether Space is down, so that a drag pans.
    View { input: ViewInput, space: bool },
    Scene(SceneMsg),
    Terrain(TerrainMsg),
    Track(TrackMsg),
    Vehicle(VehicleMsg),
    Tick(Controls),
    // Commits a change once the button is up, and rebuilds what the 3D view
    // shows, so that the next step's input finds it.
    Prepare,
}

pub struct Veehiicuul {
    pub game: Game,
    pub mode: usize,
    // The scene, terrain and track editors share it.
    pub viewport: Viewport,
    pub scene_editor: SceneEditor,
    pub terrain_editor: TerrainEditor,
    pub track_editor: TrackEditor,
    pub vehicle_editor: VehicleEditor,
    // `committed` is the document as of the last change.
    undo: Vec<Document>,
    redo: Vec<Document>,
    committed: Document,
    pub saved: Document,
    // As of the end of the frame's messages.
    unsaved_now: bool,
    // The wheel's over Play's view, for the step's Tick.
    pending_notches: f64,
    // The frame's time, from its last step on, and the last frame's until then,
    // so that the car moves once a frame, after the frame's input.
    clock: f64,
    save_folder: PathBuf,
    pub status: String,
    drawing: Option<Drawing>,
    eye: Eye,
    instances: Vec<Instance>,
}

impl Veehiicuul {
    pub fn new(game: Game, save_folder: PathBuf) -> Veehiicuul {
        let scene = game.current_scene();
        let viewport = Viewport::new(scene.camera_center, scene.camera_height);
        Veehiicuul {
            committed: game.document.clone(),
            saved: game.document.clone(),
            unsaved_now: false,
            eye: Eye::game(game.camera_center(), game.camera.height),
            game,
            mode: PLAY,
            viewport,
            scene_editor: SceneEditor::default(),
            terrain_editor: TerrainEditor::default(),
            track_editor: TrackEditor::default(),
            vehicle_editor: VehicleEditor::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            pending_notches: 0.0,
            clock: 0.0,
            save_folder,
            status: String::new(),
            drawing: None,
            instances: Vec::new(),
        }
    }

    // A script's data folder is its output folder, so that a scripted run
    // leaves the game's files alone.
    pub fn start(startup: &mut Startup) -> Result<Veehiicuul, String> {
        let settings = GameSettings::read(&mut startup.settings);
        let mut notices = Vec::new();
        let game = Game::load(Path::new(FOLDER), &settings, &mut notices)?;
        for notice in notices {
            startup.notify(Severity::Warning, "Settings.json", &notice);
        }
        Ok(Veehiicuul::new(game, startup.data_folder.clone()))
    }

    pub fn unsaved(&self) -> bool {
        self.game.document != self.saved
    }

    fn commit(&mut self) {
        if self.game.document != self.committed {
            let before = std::mem::replace(&mut self.committed, self.game.document.clone());
            self.undo.push(before);
            if self.undo.len() > HISTORY {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.game.document != self.committed
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    // The document that comes back is another one, so the track editor's drag
    // ends, and the vehicle's name goes in its field even while it's typed in.
    pub fn undo(&mut self) {
        self.commit();
        if let Some(before) = self.undo.pop() {
            let after = self.game.replace_document(before, self.clock);
            self.redo.push(after);
            self.committed = self.game.document.clone();
            self.track_editor.end_drag();
            self.vehicle_editor.sync_name(&self.game.document, self.game.vehicle);
        }
    }

    pub fn redo(&mut self) {
        if let Some(after) = self.redo.pop() {
            let before = self.game.replace_document(after, self.clock);
            self.undo.push(before);
            self.committed = self.game.document.clone();
            self.track_editor.end_drag();
            self.vehicle_editor.sync_name(&self.game.document, self.game.vehicle);
        }
    }

    // Also deletes the files of scenes the document no longer has, like an
    // undone new scene.
    pub fn save(&mut self) {
        let changed = self.game.document.changed_files(&self.saved);
        let removed = self.game.document.removed_files(&self.saved);
        if changed.is_empty() && removed.is_empty() {
            self.status = "Nothing to save".to_string();
            return;
        }
        for (path, text) in &changed {
            if let Err(problem) = files::write(&self.save_folder.join(path), text) {
                self.status = problem;
                return;
            }
        }
        for path in &removed {
            match std::fs::remove_file(self.save_folder.join(path)) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    self.status = format!("Couldn't remove {path}: {error}");
                    return;
                }
            }
        }
        let names: Vec<&str> = changed.iter().map(|(path, _)| path.as_str()).collect();
        self.status = match (names.is_empty(), removed.is_empty()) {
            (false, true) => format!("Saved {}", names.join(", ")),
            (false, false) => format!("Saved {} and removed {}", names.join(", "), removed.join(", ")),
            (true, _) => format!("Removed {}", removed.join(", ")),
        };
        self.saved = self.game.document.clone();
    }

    pub fn new_scene(&mut self, seconds: f64) {
        let scenes = &self.game.document.scenes;
        let name = (scenes.len() + 1..)
            .map(|number| format!("Scene {number}"))
            .find(|name| scenes.iter().all(|scene| scene.name != *name))
            .unwrap();
        let scene = Scene::new(&name);
        self.viewport = Viewport::new(scene.camera_center, scene.camera_height);
        self.game.document.scenes.push(scene);
        self.game.go_to_scene(self.game.document.scenes.len() - 1, seconds);
    }

    // The game's clock doesn't run in the editors.
    pub fn go_to(&mut self, mode: usize, seconds: f64) {
        self.mode = mode;
        self.game.keep_in_document();
        if mode == PLAY {
            self.game.camera.height = self.game.default_height();
            self.game.put_at_start(seconds);
            self.game.resume(seconds);
        }
    }

    fn view_input(&mut self, input: ViewInput, space: bool, ctx: &Context<Message>) {
        let size = [ctx.size().width, ctx.size().height];
        let scene = self.game.scene;
        match self.mode {
            PLAY => self.pending_notches += f64::from(input.wheel.y),
            SCENE => {
                let ground = self.viewport.apply(&input, space, size);
                self.scene_editor.view_input(ground, &mut self.game.document, &self.game.models, scene);
            }
            TERRAIN => {
                let ground = self.viewport.apply(&input, space, size);
                self.terrain_editor.view_input(ground, &mut self.game.document.scenes[scene].terrain);
            }
            TRACK => {
                let ground = self.viewport.apply(&input, space, size);
                self.track_editor.view_input(ground, &mut self.game.document.scenes[scene].track, self.viewport.eye, size);
            }
            _ => {
                let ground = self.vehicle_editor.viewport.apply(&input, space, size);
                self.vehicle_editor.view_input(ground, &mut self.game.document, self.game.vehicle, size);
            }
        }
    }

    fn commands(&self, ui: &mut Ui, tree: &mut Tree<Message>, mut bar: Rect) {
        let tabs = bar.cut_left(SelectorBar::<Message>::width(ui, &MODES), SPACE_XXL);
        let tabs = Rect::new(tabs.x, ui.content_top(), tabs.width, APP_BAR_HEIGHT);
        tree.add("Mode", tabs, SelectorBar::new(self.mode, &MODES).on_select(Message::Mode));

        let save = Button::new("Save").icon(Icon::Save).on_press(Message::Save);
        let save = if self.unsaved_now { save.accent() } else { save };
        let undo = Button::new("Undo").icon(Icon::Undo).on_press(Message::Undo);
        let redo = Button::new("Redo").icon(Icon::Redo).on_press(Message::Redo);
        let new_scene = Button::new("New scene").icon(Icon::Add).on_press(Message::NewScene);
        let save_area = bar.cut_right(save.width(ui), SPACE_S);
        let redo_area = bar.cut_right(redo.width(ui), SPACE_S);
        let undo_area = bar.cut_right(undo.width(ui), SPACE_L);
        let divider = bar.cut_right(1.0, SPACE_L);
        let new_scene_area = bar.cut_right(new_scene.width(ui), SPACE_S);
        let scene_area = bar.cut_right(SCENE_WIDTH, SPACE_S);
        let label_area = bar.cut_right(ui.measure("Scene", BODY).width.ceil(), SPACE_L);

        tree.add("Save", save_area, save).set_tooltip("Writes the files that changed (Ctrl+S)");
        tree.add("Redo", redo_area, redo)
            .set_enabled(self.can_redo())
            .set_tooltip("Does again what undo undid (Ctrl+Y)");
        tree.add("Undo", undo_area, undo)
            .set_enabled(self.can_undo())
            .set_tooltip("Takes back the last change (Ctrl+Z)");
        tree.draw(divider.pad(Insets::symmetric(0.0, SPACE_XS)), Divider);
        tree.add("NewScene", new_scene_area, new_scene).set_tooltip("Makes an empty scene, and goes to it");
        let names: Vec<&str> = self.game.document.scenes.iter().map(|scene| scene.name.as_str()).collect();
        tree.add("Scene", scene_area, ComboBox::new(self.game.scene, &names).on_select(Message::GoScene));
        tree.draw(label_area, Text::label("Scene").secondary());

        if self.mode != PLAY {
            let label = "The game's angle";
            let area = bar.left_strip(CheckBox::<Message>::width(ui, label));
            let viewport = if self.mode == VEHICLES { &self.vehicle_editor.viewport } else { &self.viewport };
            tree.add("GameAngle", area, CheckBox::new(viewport.game_angle(), label).on_change(Message::GameAngle))
                .set_tooltip("Shows the view as the game does, instead of straight down");
        }
    }

    fn status_items(&self) -> Vec<Status> {
        let mut items = vec![
            Status::shortcut("Ctrl+S", "Save"),
            Status::shortcut("Ctrl+Z", "Undo"),
            Status::shortcut("Ctrl+Y", "Redo"),
        ];
        if self.mode == PLAY {
            items.push(Status::shortcut("F2", if self.game.show_card { "Hide the card" } else { "Show the card" }));
        } else {
            items.push(Status::shortcut("Space", "Pan, with a drag"));
            items.push(Status::shortcut("Wheel", "Zoom"));
        }
        items.push(Status::shortcut("F9", "Theme"));
        items.push(Status::Spacer);
        if !self.status.is_empty() {
            items.push(Status::text(&self.status));
        }
        items.push(if self.unsaved_now {
            Status::indicator(Severity::Warning, "Unsaved changes")
        } else {
            Status::indicator(Severity::Success, "No unsaved changes")
        });
        items
    }

    fn build_view(&mut self) {
        let game = &self.game;
        let document = &game.document;
        let models = &game.models;
        let mut instances = Vec::new();
        if self.mode == VEHICLES {
            if let Some((model, materials)) = document.vehicle_materials(models, game.vehicle) {
                instances.push(Instance {
                    model,
                    position: [0.0, 0.0],
                    heading: SHOWN_HEADING.to_radians(),
                    scale: 1.0,
                    materials,
                });
            }
            self.eye = self.vehicle_editor.viewport.eye;
            self.instances = instances;
            return;
        }
        let scene = game.current_scene();
        for decoration in &scene.decorations {
            if let Some(model) = models.find(&decoration.model) {
                instances.push(Instance {
                    model,
                    position: decoration.pose.position,
                    heading: decoration.pose.radians(),
                    scale: decoration.scale,
                    materials: document.model_materials(models, model),
                });
            }
        }
        for parked in &scene.parked {
            if let Some(vehicle) = document.vehicles.find(&parked.vehicle)
                && let Some((model, materials)) = document.vehicle_materials(models, vehicle)
            {
                instances.push(Instance {
                    model,
                    position: parked.pose.position,
                    heading: parked.pose.radians(),
                    scale: 1.0,
                    materials,
                });
            }
        }
        let (position, heading) = if self.mode == PLAY {
            (game.car.position, game.car.heading)
        } else {
            (scene.track.start.position, scene.track.start.radians())
        };
        if let Some((model, materials)) = document.vehicle_materials(models, game.vehicle) {
            instances.push(Instance {
                model,
                position,
                heading,
                scale: 1.0,
                materials,
            });
        }
        self.eye = if self.mode == PLAY {
            Eye::game(game.camera_center(), game.camera.height)
        } else {
            self.viewport.eye
        };
        self.instances = instances;
    }
}

impl Program for Veehiicuul {
    type Message = Message;

    fn title(&self) -> String {
        NAME.to_string()
    }

    fn input(&self, ui: &Ui) -> Vec<Message> {
        let mut messages = Vec::new();
        if ui.shortcut(Modifiers::CONTROL, Key::S) {
            messages.push(Message::Save);
        }
        if ui.shortcut(Modifiers::CONTROL, Key::Z) {
            messages.push(Message::Undo);
        }
        if ui.shortcut(Modifiers::CONTROL, Key::Y) {
            messages.push(Message::Redo);
        }
        messages.push(Message::Tick(Controls::read(ui, 0.0)));
        messages.push(Message::Prepare);
        messages
    }

    fn update(&mut self, message: Message, ctx: &mut Context<Message>) {
        match message {
            Message::Mode(mode) => {
                if mode != self.mode {
                    self.go_to(mode, self.clock);
                }
            }
            Message::Save => self.save(),
            Message::Undo => self.undo(),
            Message::Redo => self.redo(),
            Message::NewScene => self.new_scene(self.clock),
            Message::GoScene(scene) => {
                if scene != self.game.scene {
                    self.game.go_to_scene(scene, self.clock);
                    let current = self.game.current_scene();
                    self.viewport = Viewport::new(current.camera_center, current.camera_height);
                }
            }
            Message::GameAngle(game_angle) => {
                let viewport = if self.mode == VEHICLES { &mut self.vehicle_editor.viewport } else { &mut self.viewport };
                viewport.set_game_angle(game_angle);
            }
            Message::View { input, space } => self.view_input(input, space, ctx),
            Message::Scene(message) => self.scene_editor.apply(message, &mut self.game.document, &self.game.models, self.game.scene),
            Message::Terrain(message) => {
                let scene = self.game.scene;
                self.terrain_editor.apply(message, &mut self.game.document.scenes[scene].terrain);
            }
            Message::Track(message) => {
                let scene = self.game.scene;
                self.track_editor.apply(message, &mut self.game.document.scenes[scene].track);
            }
            Message::Vehicle(message) => self.vehicle_editor.apply(message, &mut self.game.document, &self.game.models, &mut self.game.vehicle),
            Message::Tick(mut controls) => {
                if ctx.last_step() {
                    self.clock = ctx.time();
                }
                if self.mode == PLAY {
                    controls.notches = std::mem::take(&mut self.pending_notches);
                    self.game.update(&controls, self.clock);
                }
            }
            Message::Prepare => {
                self.pending_notches = 0.0;
                self.game.keep_in_document();
                // Undo can take away what's picked, even during a drag.
                self.scene_editor.keep_picked(&self.game.document, self.game.scene);
                let current = &self.game.document.scenes[self.game.scene];
                self.track_editor.curve = self.track_editor.curve.min(current.track.islands.len());
                self.terrain_editor.color = self.terrain_editor.color.min(current.terrain.palette.len().saturating_sub(1) as u8);
                if !ctx.is_focused("Vehicles/Name") {
                    self.vehicle_editor.sync_name(&self.game.document, self.game.vehicle);
                }
                let size = [ctx.size().width, ctx.size().height];
                self.track_editor.hover(&current.track, self.viewport.eye, size);
                self.vehicle_editor.hover(&self.game.document, self.game.vehicle, size);
                // A drag is one change.
                if !ctx.input().button_down(MouseButton::Left) {
                    self.commit();
                }
                self.game.shape();
                self.unsaved_now = self.unsaved();
                self.build_view();
            }
        }
    }

    fn view(&self, ui: &mut Ui) -> Tree<Message> {
        let mut tree = Tree::new();
        // First, so that the bars, the notices and the cards cover it.
        let view = editing::view_area(ui);
        match self.mode {
            PLAY => {
                tree.add("Play/View", view, View::new().on_input(|input| Message::View { input, space: false }));
            }
            mode => {
                let name = ["", "Scene/View", "Terrain/View", "Track/View", "Vehicles/View"][mode];
                let viewport = if mode == VEHICLES { &self.vehicle_editor.viewport } else { &self.viewport };
                tree.add(name, view, GroundView { panning: viewport.panning() });
            }
        }
        let shell = tree.shell(ui, AppBar::new(Icon::Car, NAME), false, Some(self.status_items()));
        self.commands(ui, &mut tree, shell.commands);
        let scene = self.game.scene;
        match self.mode {
            PLAY => {
                if self.game.show_card {
                    play_card(&self.game, ui, &mut tree, shell.page);
                }
            }
            SCENE => {
                self.scene_editor
                    .view(ui, &mut tree, shell.page, view, &self.viewport, &self.game.document, &self.game.models, scene);
            }
            TERRAIN => {
                self.terrain_editor
                    .view(ui, &mut tree, shell.page, view, &self.viewport, &self.game.document.scenes[scene].terrain);
            }
            TRACK => {
                let problems = &self.game.last_shape().problems;
                self.track_editor
                    .view(ui, &mut tree, shell.page, view, &self.viewport, &self.game.document.scenes[scene].track, problems);
            }
            _ => {
                self.vehicle_editor
                    .view(ui, &mut tree, shell.page, view, &self.game.document, &self.game.models, self.game.vehicle);
            }
        }
        tree
    }

    fn prepare(&mut self, gpu: &mut Gpu) -> windows_core::Result<()> {
        self.drawing = Some(Drawing::new(gpu, &self.game.models)?);
        Ok(())
    }

    fn render(&mut self, gpu: &mut Gpu, frame: &Frame) -> windows_core::Result<()> {
        let Some(drawing) = &mut self.drawing else {
            return Ok(());
        };
        let scene = self.game.current_scene();
        let (background, ground) = if self.mode == VEHICLES {
            (None, None)
        } else {
            let ground = Ground {
                terrain: &scene.terrain,
                track: &scene.track,
                shape: self.game.last_shape(),
            };
            (Some(srgb(scene.background)), Some(ground))
        };
        let view = Scene3d {
            eye: self.eye,
            background,
            ground,
            instances: &self.instances,
        };
        drawing.draw(gpu, frame, &view)
    }

    fn state(&self) -> Value {
        let mut members: Vec<(String, Value)> = vec![
            ("Mode".to_string(), MODES[self.mode].into()),
            ("Unsaved".to_string(), self.unsaved().into()),
            ("Status".to_string(), self.status.clone().into()),
            ("Undo".to_string(), self.undo.len().into()),
        ];
        members.extend(self.game.state().into_iter().map(|(name, value)| (name.to_string(), value)));
        let document = &self.game.document;
        let scene = self.game.scene;
        let track = &document.scenes[scene].track;
        members.push(("SceneEditor".to_string(), self.scene_editor.state(document, scene)));
        members.push(("TerrainEditor".to_string(), self.terrain_editor.state(&document.scenes[scene].terrain)));
        members.push(("TrackEditor".to_string(), self.track_editor.state(track, &self.game.last_shape().problems)));
        members.push(("VehicleEditor".to_string(), self.vehicle_editor.state(document, self.game.vehicle)));
        Value::Object(members)
    }
}

// What each does, with the gamepad, then with the keyboard. A "+" joins keys
// that go together.
const CONTROLS: [(&str, &[&str], &[&str]); 9] = [
    ("Drive", &["Right stick"], &["Arrows", "WASD"]),
    ("Brake", &["LT"], &["Space"]),
    ("Back to the start", &["X"], &["R"]),
    ("Vehicle", &["D-pad"], &["Q", "E"]),
    ("Scene", &["D-pad"], &["PageUp", "PageDown"]),
    ("Camera", &["Menu"], &["C"]),
    ("Zoom", &["RB+Left stick"], &["Wheel"]),
    ("Zoom back", &["Y"], &["Home"]),
    ("Hide this", &["View"], &["F2"]),
];
const LABEL_WIDTH: f32 = 136.0;
const COLUMN_GAP: f32 = SPACE_XL;
const KEYCAP_ROW: f32 = 28.0;
const LINE_GAP: f32 = SPACE_XS;

fn ways_width(ui: &mut Ui, ways: &[&str]) -> f32 {
    let mut width = 0.0;
    for (index, way) in ways.iter().enumerate() {
        if index > 0 {
            width += SPACE_S;
        }
        width += Keycaps::width(ui.fonts(), way);
    }
    width
}

fn draw_ways(ui: &mut Ui, tree: &mut Tree<Message>, origin: Point, ways: &[&str]) {
    let mut x = origin.x;
    for (index, way) in ways.iter().enumerate() {
        if index > 0 {
            x += SPACE_S;
        }
        let width = Keycaps::width(ui.fonts(), way);
        tree.draw(Rect::new(x, origin.y, width, KEYCAP_HEIGHT), Keycaps::new(*way));
        x += width;
    }
}

// Returns the card's area.
pub fn play_card(game: &Game, ui: &mut Ui, tree: &mut Tree<Message>, page: Rect) -> Rect {
    let vehicle = game.current_vehicle();
    let rates = vehicle.acceleration;
    let camera = if game.camera.follow { "Following the car" } else { "Fixed" };
    let gamepad = if ui.gamepad().connected { "Connected" } else { "None, so drive with the keys" };
    let rows = [
        ("Vehicle", format!("{}, {} of {}", vehicle.name, game.vehicle + 1, game.document.vehicles.list.len())),
        (
            "Accelerates",
            format!("{} ahead, {} in reverse, {} left, {} right", rates.forward, rates.reverse, rates.left, rates.right),
        ),
        ("Speed", format!("{:.1} units a second", game.car.speed())),
        ("Camera", format!("{camera}, {:.0} units tall", game.camera.height)),
        ("Crashes", game.crashes.to_string()),
        ("Gamepad", gamepad.to_string()),
    ];
    let problem = game.last_shape().problems.first().cloned();
    let scene = &game.current_scene().name;
    let scenes = format!("Scene {} of {}", game.scene + 1, game.document.scenes.len());

    let title_width = ui.measure(scene, BODY_STRONG).width + SPACE_S + ui.measure(&scenes, CAPTION).width;
    let rows_width = rows
        .iter()
        .map(|(_, value)| LABEL_WIDTH + ui.measure(value, BODY).width)
        .fold(0.0, f32::max);
    let (gamepad_header, keyboard_header) = (ui.measure("Gamepad", CAPTION).width, ui.measure("Keyboard", CAPTION).width);
    let gamepad_width = CONTROLS
        .iter()
        .map(|(_, gamepad, _)| ways_width(ui, gamepad))
        .fold(gamepad_header, f32::max)
        .ceil();
    let keyboard_width = CONTROLS
        .iter()
        .map(|(_, _, keyboard)| ways_width(ui, keyboard))
        .fold(keyboard_header, f32::max);
    let controls_width = LABEL_WIDTH + gamepad_width + COLUMN_GAP + keyboard_width;
    let content_width = title_width
        .max(rows_width)
        .max(controls_width)
        .min(page.width - CARD_PADDING * 2.0)
        .ceil();
    let problem_bar = problem
        .as_deref()
        .map(|problem| InfoBar::<Message>::new(Severity::Warning, "The track has a problem", problem));
    let problem_height = problem_bar.as_ref().map_or(0.0, |bar| SPACE_M + bar.height(ui, content_width));
    let rows_height = BODY.line_height * rows.len() as f32 + LINE_GAP * (rows.len() - 1) as f32;
    let heading_height = BODY_STRONG.line_height + SPACE_XS + 1.0;
    let controls_height = SPACE_L + heading_height + SPACE_S + KEYCAP_ROW * CONTROLS.len() as f32;
    let content_height = rows_height + problem_height + controls_height;
    let card = Card::new(scene).subtitle(&scenes).floating();
    let height = card.height_around(content_height);
    let area = Rect::new(page.x, page.bottom() - height, content_width + CARD_PADDING * 2.0, height);

    tree.card(ui, Some("Play/Card"), area, card, |ui, card, areas| {
        let mut content = areas.content;
        for (index, (label, value)) in rows.iter().enumerate() {
            let gap = if index + 1 < rows.len() { LINE_GAP } else { 0.0 };
            card.draw(content.cut_top(BODY.line_height, gap), Field::new(*label, LABEL_WIDTH, value.clone()));
        }
        if let Some(bar) = problem_bar {
            content.cut_top(SPACE_M, 0.0);
            let height = bar.height(ui, content.width);
            card.add("Play/Problem", content.cut_top(height, 0.0), bar);
        }
        content.cut_top(SPACE_L, 0.0);
        let heading = content.cut_top(heading_height, SPACE_S);
        let line = heading.top_strip(BODY_STRONG.line_height);
        let keyboard_x = line.x + LABEL_WIDTH + gamepad_width + COLUMN_GAP;
        card.draw(line, Text::heading("Controls"));
        card.draw(Rect::new(line.x + LABEL_WIDTH, line.y, gamepad_width, line.height), Text::caption("Gamepad"));
        card.draw(Rect::new(keyboard_x, line.y, line.right() - keyboard_x, line.height), Text::caption("Keyboard"));
        card.draw(heading.bottom_strip(1.0), Divider);
        for (does, gamepad, keyboard) in CONTROLS {
            let row = content.cut_top(KEYCAP_ROW, 0.0);
            let top = (row.center().y - KEYCAP_HEIGHT / 2.0).round();
            card.draw(row.left_strip(LABEL_WIDTH - SPACE_S), Text::label(does).secondary());
            draw_ways(ui, card, Point::new(row.x + LABEL_WIDTH, top), gamepad);
            draw_ways(ui, card, Point::new(keyboard_x, top), keyboard);
        }
    });
    area
}
