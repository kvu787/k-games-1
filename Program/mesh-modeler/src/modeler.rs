// The modeler's state and its commands.

use std::path::PathBuf;

use graphics::{Frame, Gpu};
use gui_1::{Color, Context, DialogResult, Program, Rect, Severity, Startup, Theme, Tree, Ui, ViewInput};
use json::Value;
use math::Vector3;
use polygon_mesh::{Selection, Shading, SubdivisionSurface};
use simple_paint::orthographic::build_object_transforms;
use windows_core::Result;

use crate::camera::{Camera, Viewpoint};
use crate::cards;
use crate::document::{self, Document};
use crate::editing::{Axis, Editor, Mode, OperationKind, Primitive, Tool};
use crate::interaction;
use crate::overlay::{self, Look};
use crate::paint::{MAXIMUM_PAINTS, Paint, next_color};
use crate::viewport::{Scene, Shader, Viewport};

pub const TITLE: &str = "Mesh Modeler";
pub const MAXIMUM_LEVELS: u32 = 4;
// As Blender's auto smooth does.
pub const SMOOTH_ANGLE_DEGREES: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
    ExportObj,
    Undo,
    Redo,
    SelectAll,
    SelectNone,
    InvertSelection,
    VertexMode,
    EdgeMode,
    FaceMode,
    SelectTool,
    PaintTool,
    LoopCutTool,
    Move,
    Rotate,
    Scale,
    Extrude,
    Inset,
    Fill,
    Merge,
    Subdivide,
    Delete,
    DeleteFaces,
    FlipNormals,
    RecalculateNormals,
    Crease,
    ClearCrease,
    AssignPaint,
    AddPaint,
    RemovePaint,
    Add(Primitive),
    FrameAll,
    FrameSelected,
    View(Viewpoint),
    Level(u32),
    ToggleShader,
    ToggleSmooth,
    ToggleXray,
    ToggleGrid,
    ToggleTheme,
}

// Labels, which menus return, and shortcuts, of which menus show the first.
pub const COMMANDS: &[(Command, &str, &[&str])] = &[
    (Command::New, "New", &["Ctrl+N"]),
    (Command::Open, "Open", &["Ctrl+O"]),
    (Command::Save, "Save", &["Ctrl+S"]),
    (Command::SaveAs, "Save as", &["Ctrl+Shift+S"]),
    (Command::ExportObj, "Export OBJ", &["Ctrl+E"]),
    (Command::Undo, "Undo", &["Ctrl+Z"]),
    (Command::Redo, "Redo", &["Ctrl+Y", "Ctrl+Shift+Z"]),
    (Command::SelectAll, "Select all", &["A", "Ctrl+A"]),
    (Command::SelectNone, "Select none", &["Alt+A"]),
    (Command::InvertSelection, "Invert selection", &["Ctrl+I"]),
    (Command::VertexMode, "Vertices", &["1"]),
    (Command::EdgeMode, "Edges", &["2"]),
    (Command::FaceMode, "Faces", &["3"]),
    (Command::SelectTool, "Select tool", &["Q"]),
    (Command::PaintTool, "Paint tool", &["P"]),
    (Command::LoopCutTool, "Loop cut tool", &["Ctrl+R"]),
    (Command::Move, "Move", &["G"]),
    (Command::Rotate, "Rotate", &["R"]),
    (Command::Scale, "Scale", &["S"]),
    (Command::Extrude, "Extrude", &["E"]),
    (Command::Inset, "Inset", &["I"]),
    (Command::Fill, "Fill", &["F"]),
    (Command::Merge, "Merge at center", &["M"]),
    (Command::Subdivide, "Subdivide", &["Ctrl+D"]),
    (Command::Delete, "Delete", &["X", "Delete"]),
    (Command::DeleteFaces, "Delete only faces", &["Shift+X"]),
    (Command::FlipNormals, "Flip normals", &["Alt+N"]),
    (Command::RecalculateNormals, "Recalculate normals", &["Shift+N"]),
    (Command::Crease, "Crease edges", &["Shift+E"]),
    (Command::ClearCrease, "Clear crease", &["Alt+E"]),
    (Command::AssignPaint, "Paint selected faces", &["Ctrl+P"]),
    (Command::AddPaint, "Add paint", &[]),
    (Command::RemovePaint, "Remove paint", &[]),
    (Command::Add(Primitive::Cube), "Cube", &[]),
    (Command::Add(Primitive::Plane), "Plane", &[]),
    (Command::Add(Primitive::Cylinder), "Cylinder", &[]),
    (Command::Add(Primitive::Cone), "Cone", &[]),
    (Command::Add(Primitive::Sphere), "UV sphere", &[]),
    (Command::Add(Primitive::Torus), "Torus", &[]),
    (Command::FrameAll, "Frame all", &["Home"]),
    (Command::FrameSelected, "Frame selected", &["Period"]),
    (Command::View(Viewpoint::Front), "Front", &["Numpad1"]),
    (Command::View(Viewpoint::Back), "Back", &["Ctrl+Numpad1"]),
    (Command::View(Viewpoint::Right), "Right", &["Numpad3"]),
    (Command::View(Viewpoint::Left), "Left", &["Ctrl+Numpad3"]),
    (Command::View(Viewpoint::Top), "Top", &["Numpad7"]),
    (Command::View(Viewpoint::Bottom), "Bottom", &["Ctrl+Numpad7"]),
    (Command::Level(0), "Off", &["Ctrl+0"]),
    (Command::Level(1), "1 level", &["Ctrl+1"]),
    (Command::Level(2), "2 levels", &["Ctrl+2"]),
    (Command::Level(3), "3 levels", &["Ctrl+3"]),
    (Command::Level(4), "4 levels", &["Ctrl+4"]),
    (Command::ToggleShader, "Unlit shader", &["Shift+Z"]),
    (Command::ToggleSmooth, "Smooth shading", &["Shift+S"]),
    (Command::ToggleXray, "X-ray", &["Alt+Z"]),
    (Command::ToggleGrid, "Grid", &["Shift+G"]),
    (Command::ToggleTheme, "Dark theme", &["F9"]),
];

impl Command {
    pub fn label(self) -> &'static str {
        COMMANDS.iter().find(|(command, _, _)| *command == self).map_or("", |(_, label, _)| label)
    }

    pub fn shortcut(self) -> Option<&'static str> {
        COMMANDS.iter().find(|(command, _, _)| *command == self).and_then(|(_, _, keys)| keys.first().copied())
    }

    pub fn from_label(label: &str) -> Option<Command> {
        COMMANDS.iter().find(|(_, known, _)| *known == label).map(|(command, _, _)| *command)
    }
}

// What waits for the unsaved changes to be saved or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    New,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prompt {
    SaveAs,
    Open,
    Unsaved(Pending),
}

impl Prompt {
    pub fn name(self) -> &'static str {
        match self {
            Prompt::SaveAs => "SaveAs",
            Prompt::Open => "OpenModel",
            Prompt::Unsaved(_) => "Unsaved",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Command(Command),
    Crease(f64),
    Primitive(usize),
    View(ViewInput),
    Operation(ViewInput),
    Constrain(Axis),
    ConfirmOperation,
    CancelOperation,
    PickPaint(usize),
    Paint(PaintEdit),
    NameDraft(String),
    OpenChoice(usize),
    OpenActivated,
    Unsaved(DialogResult),
    SaveAsResult(DialogResult),
    OpenResult(DialogResult),
    // Last in each step of a frame's input, so that the next step's input finds
    // what this one left.
    Prepare,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PaintEdit {
    Color(Color),
    Name(String),
    Brightness(f64),
    Shift(f64),
    Rotation(f64),
    Dark(f64),
    Light(f64),
}

pub struct Modeler {
    pub document: Document,
    pub editor: Editor,
    pub camera: Camera,
    pub shader: Shader,
    // Of Catmull-Clark subdivision.
    pub levels: u32,
    pub smooth: bool,
    pub xray: bool,
    pub grid: bool,
    pub crease: f32,
    pub primitive: usize,
    pub folder: PathBuf,
    pub prompt: Option<Prompt>,
    pub name_draft: String,
    pub open_choice: Option<usize>,
    pub saved_names: Vec<String>,
    after_save: Option<Pending>,
    pub message: Option<(Severity, String)>,
    pub view: Rect,
    pub scene: Scene,
    pub(crate) surface: Option<SubdivisionSurface>,
    // The document's version, levels and `smooth` of the triangles.
    built: Option<(u64, u32, bool)>,
    pub preview: Vec<[Vector3; 2]>,
    preview_key: Option<(u64, polygon_mesh::Edge, i32)>,
    viewport: Option<Viewport>,
    // The document before the edit to a paint that's under way.
    pub paint_edit: Option<document::Snapshot>,
    pub prompt_error: Option<String>,
}

impl Modeler {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            document: Document::new(),
            editor: Editor::default(),
            camera: Camera::default(),
            shader: Shader::SimplePaint,
            levels: 0,
            smooth: true,
            xray: false,
            grid: true,
            crease: 1.0,
            primitive: 0,
            folder,
            prompt: None,
            name_draft: String::new(),
            open_choice: None,
            saved_names: Vec::new(),
            after_save: None,
            message: None,
            view: Rect::ZERO,
            scene: Scene::default(),
            surface: None,
            built: None,
            preview: Vec::new(),
            preview_key: None,
            viewport: None,
            paint_edit: None,
            prompt_error: None,
        }
    }

    pub fn start(startup: &mut Startup) -> Self {
        Modeler::new(startup.data_folder.join("Models"))
    }

    pub fn surface(&self) -> Option<&SubdivisionSurface> {
        self.surface.as_ref()
    }

    fn say(&mut self, severity: Severity, message: impl Into<String>) {
        self.message = Some((severity, message.into()));
    }

    pub fn run(&mut self, ui: &mut Context<Message>, command: Command) {
        if self.editor.operation.is_some() && !matches!(command, Command::Undo | Command::Redo) {
            self.editor.confirm(&mut self.document);
        }
        if self.editor.operation.is_some() {
            self.editor.cancel(&mut self.document);
        }
        // Any command ends a paint stroke first, so that the history's steps
        // never interleave.
        self.editor.end_paint(&mut self.document);
        self.end_paint_edit();
        let pointer = ui.input().pointer.unwrap_or(self.view.center());
        match command {
            Command::New => self.ask_first(Pending::New),
            Command::Open => self.ask_first(Pending::Open),
            Command::Save => _ = self.save(),
            Command::SaveAs => self.prompt_save_as(None),
            Command::ExportObj => match self.document.export_obj(&self.folder) {
                Ok(path) => self.say(Severity::Success, format!("Exported {}", path.display())),
                Err(error) => self.say(Severity::Error, error),
            },
            Command::Undo => {
                match self.document.undo() {
                    Some(name) => self.say(Severity::Informational, format!("Undid {name}")),
                    None => self.say(Severity::Informational, "There's nothing to undo"),
                }
                // The step may have added the paint picked, and the frame's
                // next message may use it before Prepare.
                self.keep_paint_picked();
            }
            Command::Redo => {
                match self.document.redo() {
                    Some(name) => self.say(Severity::Informational, format!("Redid {name}")),
                    None => self.say(Severity::Informational, "There's nothing to redo"),
                }
                self.keep_paint_picked();
            }
            Command::SelectAll => {
                let before = self.document.snapshot();
                self.document.selection = Selection::all(&self.document.mesh).in_mode(&self.document.mesh, self.editor.mode.select_mode());
                self.document.commit("Select all", before);
            }
            Command::SelectNone => {
                let before = self.document.snapshot();
                self.document.selection = Selection::new();
                self.document.commit("Select none", before);
            }
            Command::InvertSelection => {
                let before = self.document.snapshot();
                self.document.selection = self.document.selection.inverted(&self.document.mesh, self.editor.mode.select_mode());
                self.document.commit("Invert selection", before);
            }
            Command::VertexMode => self.editor.set_mode(&mut self.document, Mode::Vertices),
            Command::EdgeMode => self.editor.set_mode(&mut self.document, Mode::Edges),
            Command::FaceMode => self.editor.set_mode(&mut self.document, Mode::Faces),
            Command::SelectTool => self.editor.tool = Tool::Select,
            Command::PaintTool => self.editor.tool = Tool::Paint,
            Command::LoopCutTool => self.editor.tool = Tool::LoopCut,
            Command::Move => _ = self.editor.begin(&mut self.document, OperationKind::Move, pointer, &self.camera, self.view),
            Command::Rotate => _ = self.editor.begin(&mut self.document, OperationKind::Rotate, pointer, &self.camera, self.view),
            Command::Scale => _ = self.editor.begin(&mut self.document, OperationKind::Scale, pointer, &self.camera, self.view),
            Command::Extrude => _ = self.editor.extrude(&mut self.document, pointer, &self.camera, self.view),
            Command::Inset => _ = self.editor.inset(&mut self.document, pointer, &self.camera, self.view),
            Command::Fill => self.editor.fill(&mut self.document),
            Command::Merge => self.editor.merge(&mut self.document),
            Command::Subdivide => self.editor.subdivide(&mut self.document),
            Command::Delete => self.editor.delete(&mut self.document),
            Command::DeleteFaces => self.editor.delete_only_faces(&mut self.document),
            Command::FlipNormals => self.editor.flip(&mut self.document),
            Command::RecalculateNormals => self.editor.recalculate_normals(&mut self.document),
            Command::Crease => self.editor.crease(&mut self.document, self.crease),
            Command::ClearCrease => self.editor.crease(&mut self.document, 0.0),
            Command::AssignPaint => self.editor.assign_paint(&mut self.document),
            Command::AddPaint => {
                let before = self.document.snapshot();
                let count = self.document.paints.len();
                let paint = Paint::new(&format!("Paint {}", count + 1), next_color(count));
                match self.document.add_paint(paint) {
                    Some(index) => {
                        self.editor.active_paint = index;
                        self.document.commit("Add paint", before);
                    }
                    None => self.say(Severity::Warning, format!("A model has at most {MAXIMUM_PAINTS} paints")),
                }
            }
            Command::RemovePaint => {
                let before = self.document.snapshot();
                let index = self.editor.active_paint;
                if self.document.remove_paint(index) {
                    self.editor.active_paint = index.min(self.document.paints.len() - 1);
                    self.document.commit("Remove paint", before);
                } else {
                    self.say(Severity::Warning, "A model needs a paint");
                }
            }
            Command::Add(primitive) => self.editor.add_primitive(&mut self.document, primitive),
            Command::FrameAll => {
                if let Some([minimum, maximum]) = self.document.mesh.bounds() {
                    self.camera.frame(minimum, maximum);
                }
            }
            Command::FrameSelected => {
                let mesh = &self.document.mesh;
                let points: Vec<Vector3> = self.document.selection.vertices.iter().filter(|vertex| (**vertex as usize) < mesh.positions.len()).map(|vertex| mesh.position(*vertex)).collect();
                if let Some(first) = points.first() {
                    let (minimum, maximum) = points.iter().fold((*first, *first), |(low, high), point| {
                        (std::array::from_fn(|axis| low[axis].min(point[axis])), std::array::from_fn(|axis| high[axis].max(point[axis])))
                    });
                    self.camera.frame(minimum, maximum);
                } else {
                    self.say(Severity::Informational, "Select something to frame it");
                }
            }
            Command::View(viewpoint) => self.camera.look_from(viewpoint),
            Command::Level(levels) => self.levels = levels.min(MAXIMUM_LEVELS),
            Command::ToggleShader => {
                self.shader = match self.shader {
                    Shader::SimplePaint => Shader::Unlit,
                    Shader::Unlit => Shader::SimplePaint,
                }
            }
            Command::ToggleSmooth => self.smooth = !self.smooth,
            Command::ToggleXray => self.xray = !self.xray,
            Command::ToggleGrid => self.grid = !self.grid,
            Command::ToggleTheme => ui.toggle_theme(),
        }
    }

    pub fn can(&self, command: Command) -> bool {
        let selection = &self.document.selection;
        match command {
            Command::Undo => self.document.undo_name().is_some(),
            Command::Redo => self.document.redo_name().is_some(),
            Command::Move | Command::Rotate | Command::Scale | Command::FrameSelected => !selection.vertices.is_empty(),
            Command::Extrude => !selection.faces.is_empty() || !selection.edges.is_empty(),
            Command::Inset | Command::Subdivide | Command::FlipNormals | Command::DeleteFaces | Command::AssignPaint => !selection.faces.is_empty(),
            Command::Fill => selection.vertices.len() >= 3,
            Command::Merge => selection.vertices.len() >= 2,
            Command::Delete => self.editor.mode.has_selected(selection),
            Command::SelectNone => !selection.is_empty(),
            Command::Crease | Command::ClearCrease => !selection.edges.is_empty(),
            Command::AddPaint => self.document.paints.len() < MAXIMUM_PAINTS,
            Command::RemovePaint => self.document.paints.len() > 1,
            _ => true,
        }
    }

    pub fn checked(&self, command: Command) -> Option<bool> {
        Some(match command {
            Command::ToggleShader => self.shader == Shader::Unlit,
            Command::ToggleSmooth => self.smooth,
            Command::ToggleXray => self.xray,
            Command::ToggleGrid => self.grid,
            Command::Level(levels) => self.levels == levels,
            Command::VertexMode => self.editor.mode == Mode::Vertices,
            Command::EdgeMode => self.editor.mode == Mode::Edges,
            Command::FaceMode => self.editor.mode == Mode::Faces,
            Command::SelectTool => self.editor.tool == Tool::Select,
            Command::PaintTool => self.editor.tool == Tool::Paint,
            Command::LoopCutTool => self.editor.tool == Tool::LoopCut,
            _ => return None,
        })
    }

    fn ask_first(&mut self, pending: Pending) {
        if self.document.dirty {
            self.prompt = Some(Prompt::Unsaved(pending));
        } else {
            self.proceed(pending);
        }
    }

    pub fn proceed(&mut self, pending: Pending) {
        match pending {
            Pending::New => {
                self.replace_document(Document::new());
                self.editor.reset();
                self.camera = Camera::default();
                self.prompt = None;
                self.say(Severity::Informational, "Started a new model");
            }
            Pending::Open => {
                self.saved_names = document::saved_names(&self.folder);
                self.open_choice = self.saved_names.iter().position(|name| *name == self.document.name).or((!self.saved_names.is_empty()).then_some(0));
                self.prompt = Some(Prompt::Open);
            }
        }
    }

    pub fn prompt_save_as(&mut self, after: Option<Pending>) {
        self.name_draft = self.document.name.clone();
        self.after_save = after;
        self.prompt = Some(Prompt::SaveAs);
    }

    pub fn save(&mut self) -> bool {
        if self.document.name == document::UNTITLED {
            self.prompt_save_as(None);
            return false;
        }
        match self.document.save(&self.folder) {
            Ok(path) => {
                self.say(Severity::Success, format!("Saved {}", path.display()));
                true
            }
            Err(error) => {
                self.say(Severity::Error, error);
                false
            }
        }
    }

    // Returns what was pending on the save.
    pub fn save_as(&mut self) -> std::result::Result<Option<Pending>, String> {
        let name = self.name_draft.trim().to_string();
        if !document::valid_name(&name) {
            return Err("A name can't be empty, end with a period, or have any of < > : \" / \\ | ? *.".to_string());
        }
        // Save would ask for a name forever.
        if name == document::UNTITLED {
            return Err(format!("{} is what a model without a name is called. Give this one a name of its own.", document::UNTITLED));
        }
        let previous = std::mem::replace(&mut self.document.name, name);
        match self.document.save(&self.folder) {
            Ok(path) => {
                self.prompt = None;
                self.say(Severity::Success, format!("Saved {}", path.display()));
                Ok(self.after_save.take())
            }
            Err(error) => {
                self.document.name = previous;
                Err(error)
            }
        }
    }

    pub fn open_chosen(&mut self) {
        let Some(name) = self.open_choice.and_then(|index| self.saved_names.get(index)).cloned() else {
            return;
        };
        match Document::open(&self.folder, &name) {
            Ok(document) => {
                self.replace_document(document);
                self.editor.reset();
                if let Some([minimum, maximum]) = self.document.mesh.bounds() {
                    self.camera.frame(minimum, maximum);
                }
                self.prompt = None;
                self.say(Severity::Success, format!("Opened {name}"));
            }
            Err(error) => self.say(Severity::Error, error),
        }
    }

    // Documents count their own versions, so the new one's may equal the
    // last's, and what's cached must be forgotten.
    fn replace_document(&mut self, document: Document) {
        self.document = document;
        self.built = None;
        self.preview_key = None;
    }

    fn keep_paint_picked(&mut self) {
        self.editor.active_paint = self.editor.active_paint.min(self.document.paints.len() - 1);
    }

    // The edit is one step of the history until the control is let go of.
    pub fn begin_paint_edit(&mut self) {
        if self.paint_edit.is_none() {
            self.paint_edit = Some(self.document.snapshot());
        }
    }

    pub fn end_paint_edit(&mut self) {
        if let Some(before) = self.paint_edit.take() {
            self.document.commit("Edit paint", before);
        }
    }

    pub fn prepare_scene(&mut self, theme: &Theme) {
        let view = self.view;
        let key = (self.document.version, self.levels, self.smooth);
        if self.built != Some(key) {
            let shading = if self.smooth { Shading::Smooth { angle: SMOOTH_ANGLE_DEGREES.to_radians() } } else { Shading::Flat };
            self.surface = (self.levels > 0).then(|| self.document.mesh.catmull_clark(self.levels));
            self.scene.triangles = match &self.surface {
                Some(surface) => surface.mesh.triangulate(shading),
                None => self.document.mesh.triangulate(shading),
            };
            self.scene.version += 1;
            self.built = Some(key);
        }
        interaction::hover(self);
        self.update_preview();
        let background = theme.card_opaque();
        self.scene.view = view;
        self.scene.background = [background.r, background.g, background.b, 1.0];
        self.scene.shader = self.shader;
        if view.width >= 1.0 && view.height >= 1.0 {
            self.scene.world_to_clip = self.camera.world_to_clip(view);
            if let Ok(transforms) = build_object_transforms(&self.camera.view(), &self.camera.projection(view)) {
                self.scene.transforms = transforms;
            }
        }
        let paints = &self.document.paints;
        for index in 0..MAXIMUM_PAINTS {
            let paint = paints.get(index).unwrap_or(&paints[0]);
            self.scene.materials[index] = paint.material();
            self.scene.colors[index] = paint.unlit_color();
        }
        let look = Look {
            theme,
            surface: self.surface.as_ref(),
            triangles: &self.scene.triangles,
            grid: self.grid,
            preview: &self.preview,
        };
        let (mut tested, mut through) = (std::mem::take(&mut self.scene.overlay), std::mem::take(&mut self.scene.xray));
        overlay::build(&self.document, &self.editor, &look, self.xray, &mut tested, &mut through);
        self.scene.overlay = tested;
        self.scene.xray = through;
    }

    fn update_preview(&mut self) {
        let Some((edge, fraction)) = self.editor.loop_preview.filter(|_| self.editor.tool == Tool::LoopCut) else {
            self.preview.clear();
            self.preview_key = None;
            return;
        };
        let key = (self.document.version, edge, (fraction * 100.0).round() as i32);
        if self.preview_key != Some(key) {
            self.preview = Editor::preview_loop(&self.document, edge, fraction);
            self.preview_key = Some(key);
        }
    }

    pub fn state(&self) -> Value {
        let document = &self.document;
        let mesh = &document.mesh;
        let selection = &document.selection;
        let numbers = |values: Vec<Value>| Value::Array(values);
        let operation = self.editor.operation.as_ref().map_or(Value::Null, |operation| {
            object(vec![
                ("Kind", Value::from(operation.kind.name())),
                ("Axis", Value::from(operation.axis.name())),
                ("Amount", Value::from(operation.amount.as_str())),
            ])
        });
        let hover = match self.editor.hover {
            Some(crate::editing::Element::Vertex(vertex)) => Value::from(format!("Vertex {vertex}")),
            Some(crate::editing::Element::Edge(edge)) => {
                let [a, b] = edge.vertices();
                Value::from(format!("Edge {a}-{b}"))
            }
            Some(crate::editing::Element::Face(face)) => Value::from(format!("Face {face}")),
            None => Value::Null,
        };
        let materials: Vec<Value> = mesh.faces.iter().map(|face| Value::from(face.material)).collect();
        object(vec![
            ("Name", Value::from(document.name.as_str())),
            ("Dirty", Value::from(document.dirty)),
            ("Mode", Value::from(self.editor.mode.name())),
            ("Tool", Value::from(self.editor.tool.name())),
            ("Operation", operation),
            ("Hover", hover),
            (
                "Mesh",
                object(vec![
                    ("Vertices", Value::from(mesh.positions.len())),
                    ("Edges", Value::from(self.document.edges().len())),
                    ("Faces", Value::from(mesh.faces.len())),
                    ("Creases", Value::from(mesh.creases.len())),
                    ("Valid", Value::from(mesh.validate().is_ok())),
                    ("Materials", numbers(materials)),
                ]),
            ),
            (
                "Selection",
                object(vec![
                    ("Vertices", Value::from(selection.vertices.len())),
                    ("Edges", Value::from(selection.edges.len())),
                    ("Faces", Value::from(selection.faces.len())),
                    ("FaceList", numbers(selection.faces.iter().map(|face| Value::from(*face)).collect())),
                ]),
            ),
            ("Paints", Value::Array(document.paints.iter().map(|paint| Value::from(paint.name.as_str())).collect())),
            ("ActivePaint", Value::from(self.editor.active_paint)),
            ("Shader", Value::from(self.shader.name())),
            ("Subdivision", Value::from(self.levels)),
            ("SurfaceFaces", Value::from(self.surface.as_ref().map_or(mesh.faces.len(), |surface| surface.mesh.faces.len()))),
            ("Smooth", Value::from(self.smooth)),
            ("XRay", Value::from(self.xray)),
            ("Undo", document.undo_name().map_or(Value::Null, Value::from)),
            ("Redo", document.redo_name().map_or(Value::Null, Value::from)),
            ("UndoSteps", Value::from(document.undo_steps())),
            ("Prompt", self.prompt.map_or(Value::Null, |prompt| Value::from(prompt.name()))),
            ("Message", self.message.as_ref().map_or(Value::Null, |(_, message)| Value::from(message.as_str()))),
            ("EditorMessage", self.editor.message.as_ref().map_or(Value::Null, |message| Value::from(message.as_str()))),
            ("LoopPreviewEdges", Value::from(self.preview.len())),
            (
                "Camera",
                object(vec![
                    ("Yaw", Value::from(self.camera.yaw.to_degrees())),
                    ("Pitch", Value::from(self.camera.pitch.to_degrees())),
                    ("Height", Value::from(self.camera.height)),
                ]),
            ),
        ])
    }
}

fn object(members: Vec<(&str, Value)>) -> Value {
    Value::Object(members.into_iter().map(|(name, value)| (name.to_string(), value)).collect())
}

impl Modeler {
    fn finish(&mut self, _ui: &mut Context<Message>, pending: Pending) {
        self.proceed(pending);
    }

    fn answer(&mut self, ui: &mut Context<Message>, prompt: Prompt, result: DialogResult) {
        if self.prompt != Some(prompt) {
            return;
        }
        match prompt {
            Prompt::Unsaved(pending) => match result {
                DialogResult::Primary => {
                    if self.document.name == document::UNTITLED {
                        self.prompt_save_as(Some(pending));
                    } else if self.save() {
                        self.finish(ui, pending);
                    } else {
                        self.prompt = None;
                    }
                }
                DialogResult::Secondary => self.finish(ui, pending),
                DialogResult::Close => self.prompt = None,
            },
            Prompt::SaveAs => match result {
                DialogResult::Primary => match self.save_as() {
                    Ok(pending) => {
                        self.prompt_error = None;
                        if let Some(pending) = pending {
                            self.finish(ui, pending);
                        }
                    }
                    Err(error) => {
                        self.prompt_error = Some(error);
                        self.prompt = Some(Prompt::SaveAs);
                    }
                },
                _ => {
                    self.prompt = None;
                    self.prompt_error = None;
                }
            },
            Prompt::Open => match result {
                DialogResult::Primary => self.open_chosen(),
                _ => self.prompt = None,
            },
        }
    }

    fn edit_paint(&mut self, edit: PaintEdit) {
        self.begin_paint_edit();
        let paint = &mut self.document.paints[self.editor.active_paint];
        match edit {
            PaintEdit::Color(color) => paint.set_color(color),
            PaintEdit::Name(name) => paint.name = name,
            PaintEdit::Brightness(value) => paint.parameters.brightness = value,
            PaintEdit::Shift(value) => paint.parameters.shift = value,
            PaintEdit::Rotation(value) => paint.parameters.rotation_degrees = value,
            PaintEdit::Dark(value) => paint.parameters.dark_point = value,
            PaintEdit::Light(value) => paint.parameters.light_point = value,
        }
        self.document.touch();
    }
}

impl Program for Modeler {
    type Message = Message;

    fn title(&self) -> String {
        let dirty = if self.document.dirty { "*" } else { "" };
        format!("{}{dirty} - {TITLE}", self.document.name)
    }

    fn input(&self, ui: &Ui) -> Vec<Message> {
        interaction::messages(self, ui)
    }

    fn update(&mut self, message: Message, ui: &mut Context<Message>) {
        match message {
            Message::Command(command) => self.run(ui, command),
            Message::Crease(value) => self.crease = value as f32,
            Message::Primitive(index) => self.primitive = index,
            Message::View(input) => interaction::view(self, input),
            Message::Operation(input) => interaction::operation(self, input),
            Message::Constrain(axis) => self.editor.constrain(&mut self.document, axis, &self.camera, self.view),
            Message::ConfirmOperation => self.editor.confirm(&mut self.document),
            Message::CancelOperation => self.editor.cancel(&mut self.document),
            Message::PickPaint(index) => {
                // An Undo earlier in this step may have taken the paint away.
                self.editor.active_paint = index;
                self.keep_paint_picked();
            }
            Message::Paint(edit) => self.edit_paint(edit),
            Message::NameDraft(name) => self.name_draft = name,
            Message::OpenChoice(index) => self.open_choice = Some(index),
            Message::OpenActivated => self.open_chosen(),
            Message::Unsaved(result) => {
                if let Some(prompt @ Prompt::Unsaved(_)) = self.prompt {
                    self.answer(ui, prompt, result);
                }
            }
            Message::SaveAsResult(result) => self.answer(ui, Prompt::SaveAs, result),
            Message::OpenResult(result) => self.answer(ui, Prompt::Open, result),
            Message::Prepare => {
                // Ended in the step that made the edit if nothing holds it,
                // like the wheel's over a slider, so that the frame shows it as
                // unsaved.
                if !ui.input().any_button_down() && !ui.is_focused("Paint/Name") {
                    self.end_paint_edit();
                }
                self.keep_paint_picked();
                self.view = cards::view_content(ui.bounds());
                let theme = ui.theme().clone();
                self.prepare_scene(&theme);
            }
        }
    }

    fn view(&self, ui: &mut Ui) -> Tree<Message> {
        cards::view(self, ui)
    }

    fn prepare(&mut self, gpu: &mut Gpu) -> Result<()> {
        self.viewport = Some(Viewport::new(gpu)?);
        Ok(())
    }

    fn render(&mut self, gpu: &mut Gpu, frame: &Frame) -> Result<()> {
        if let Some(viewport) = &mut self.viewport {
            viewport.draw(gpu, frame, &self.scene)?;
        }
        Ok(())
    }

    fn state(&self) -> Value {
        Modeler::state(self)
    }
}
