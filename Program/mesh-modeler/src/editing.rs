// Selecting, and the edits of the mesh, as in Blender's edit mode. Modal edits
// follow the pointer until they're kept or taken back.

use gui_1::{Point, Rect};
use math::{Matrix, Vector3, add, dot, length, normalize, scale, subtract};
use polygon_mesh::{Edge, Hit, Mesh, SelectMode, Selection, SubdivisionSurface, Triangles, primitives};

use crate::camera::Camera;
use crate::document::{Document, Snapshot};

// In pixels, like DRAG_THRESHOLD.
pub const PICK_RADIUS: f32 = 12.0;
pub const DRAG_THRESHOLD: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    Vertices,
    Edges,
    #[default]
    Faces,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Vertices, Mode::Edges, Mode::Faces];

    pub fn select_mode(self) -> SelectMode {
        match self {
            Mode::Vertices => SelectMode::Vertices,
            Mode::Edges => SelectMode::Edges,
            Mode::Faces => SelectMode::Faces,
        }
    }

    // A selection can have vertices alone in any mode, like after a merge.
    pub fn has_selected(self, selection: &Selection) -> bool {
        match self {
            Mode::Vertices => !selection.vertices.is_empty(),
            Mode::Edges => !selection.edges.is_empty(),
            Mode::Faces => !selection.faces.is_empty(),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Vertices => "Vertex",
            Mode::Edges => "Edge",
            Mode::Faces => "Face",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Paint,
    LoopCut,
}

impl Tool {
    pub const ALL: [Tool; 3] = [Tool::Select, Tool::Paint, Tool::LoopCut];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Paint => "Paint",
            Tool::LoopCut => "Loop cut",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Axis {
    #[default]
    Free,
    X,
    Y,
    Z,
    Normal,
}

impl Axis {
    pub fn name(self) -> &'static str {
        match self {
            Axis::Free => "Free",
            Axis::X => "X",
            Axis::Y => "Y",
            Axis::Z => "Z",
            Axis::Normal => "Normal",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationKind {
    Move,
    Rotate,
    Scale,
    Inset,
}

impl OperationKind {
    pub fn name(self) -> &'static str {
        match self {
            OperationKind::Move => "Move",
            OperationKind::Rotate => "Rotate",
            OperationKind::Scale => "Scale",
            OperationKind::Inset => "Inset",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Operation {
    pub kind: OperationKind,
    pub axis: Axis,
    pub name: String,
    start: Point,
    // What turning, scaling and insetting measure the pointer's angle and
    // distance from: the pivot on screen, or a point well away from the pointer
    // if it starts so near the pivot that a pixel would turn or scale too much.
    center: Point,
    pivot: Vector3,
    normal: Vector3,
    restore: Snapshot,
    base: Mesh,
    vertices: Vec<u32>,
    faces: Vec<usize>,
    pub amount: String,
    applied: Option<Applied>,
}

// What a modal edit was last applied for, and the version that it left.
#[derive(Clone, Debug, PartialEq)]
struct Applied {
    pointer: Point,
    snap: bool,
    axis: Axis,
    camera: Camera,
    view: Rect,
    version: u64,
}

// What the view draws: the surface, if the mesh is subdivided, and the
// triangles of it or of the mesh.
#[derive(Clone, Copy)]
pub struct Drawn<'a> {
    pub surface: Option<&'a SubdivisionSurface>,
    pub triangles: &'a Triangles,
}

impl Drawn<'_> {
    // The hit's face is the mesh's, not the surface's.
    pub fn hit(&self, origin: Vector3, direction: Vector3) -> Option<Hit> {
        self.triangles
            .ray_cast(origin, direction)
            .map(|hit| Hit { face: self.surface.map_or(hit.face, |surface| surface.base_faces[hit.face]), ..hit })
    }

    fn hides(&self, point: Vector3, camera: &Camera, view: Rect) -> bool {
        let (origin, direction) = camera.ray(camera.to_screen(point, view).0, view);
        let distance = dot(subtract(point, origin), direction);
        self.hit(origin, direction).is_some_and(|hit| hit.distance < distance - camera.pixel_size(view) * 3.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Vertex(u32),
    Edge(Edge),
    Face(usize),
}

pub struct Editor {
    pub mode: Mode,
    pub tool: Tool,
    pub operation: Option<Operation>,
    pub pointer: Option<Point>,
    pub hover: Option<Element>,
    // Where the press was, and the document's version after the step that its
    // selection made, if it made one.
    press: Option<(Point, Option<u64>)>,
    pub selecting_box: Option<(Point, Point)>,
    pub loop_preview: Option<(Edge, f32)>,
    // The document before the stroke.
    painting: Option<Snapshot>,
    pub active_paint: usize,
    pub message: Option<String>,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            mode: Mode::Faces,
            tool: Tool::Select,
            operation: None,
            pointer: None,
            hover: None,
            press: None,
            selecting_box: None,
            loop_preview: None,
            painting: None,
            active_paint: 0,
            message: None,
        }
    }
}

fn axis_vector(axis: Axis, normal: Vector3) -> Option<Vector3> {
    match axis {
        Axis::Free => None,
        Axis::X => Some([1.0, 0.0, 0.0]),
        Axis::Y => Some([0.0, 1.0, 0.0]),
        Axis::Z => Some([0.0, 0.0, 1.0]),
        Axis::Normal => Some(normal),
    }
}

fn scaling_along(direction: Vector3, factor: f32) -> Matrix {
    Matrix(std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            let identity = if row == column { 1.0 } else { 0.0 };
            if row < 3 && column < 3 { identity + (factor - 1.0) * direction[row] * direction[column] } else { identity }
        })
    }))
}

fn angle_of(point: Point, center: Point) -> f32 {
    (center.y - point.y).atan2(point.x - center.x)
}

// The distance on screen, and how far along the segment the nearest point is,
// from 0 to 1.
fn segment_distance(point: Point, a: Point, b: Point) -> (f32, f32) {
    let along = b - a;
    let length_squared = along.x * along.x + along.y * along.y;
    let t = if length_squared > 0.0 { (((point.x - a.x) * along.x + (point.y - a.y) * along.y) / length_squared).clamp(0.0, 1.0) } else { 0.0 };
    (point.distance(a.lerp(b, t)), t)
}

impl Editor {
    pub fn reset(&mut self) {
        *self = Editor {
            mode: self.mode,
            pointer: self.pointer,
            ..Editor::default()
        };
    }

    pub fn set_mode(&mut self, document: &mut Document, mode: Mode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        document.selection = document.selection.in_mode(&document.mesh, mode.select_mode());
        document.touch();
    }

    // The nearest element that isn't hidden, unless in X-ray. An element is
    // hidden if the ray through its own point nearest the pointer hits a face
    // in front of it: the ray through the pointer would hide what's on a face
    // that recedes from the camera.
    pub fn pick(&self, document: &Document, camera: &Camera, view: Rect, pointer: Point, see_through: bool, drawn: Drawn) -> Option<Element> {
        let mesh = &document.mesh;
        let hidden = |point: Vector3| !see_through && drawn.hides(point, camera, view);
        // Each check costs a ray, so it stops at the first that isn't hidden.
        let nearest = |mut near: Vec<(f32, Element, Vector3)>| {
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            near.into_iter().find(|(_, _, point)| !hidden(*point)).map(|(_, element, _)| element)
        };
        match self.mode {
            Mode::Vertices => nearest(
                (0..mesh.positions.len() as u32)
                    .filter_map(|vertex| {
                        let position = mesh.position(vertex);
                        let distance = camera.to_screen(position, view).0.distance(pointer);
                        (distance <= PICK_RADIUS).then_some((distance, Element::Vertex(vertex), position))
                    })
                    .collect(),
            ),
            Mode::Edges => nearest(
                document
                    .edges()
                    .iter()
                    .filter_map(|&edge| {
                        let [a, b] = edge.vertices().map(|vertex| mesh.position(vertex));
                        let (distance, t) = segment_distance(pointer, camera.to_screen(a, view).0, camera.to_screen(b, view).0);
                        (distance <= PICK_RADIUS).then(|| (distance, Element::Edge(edge), add(a, scale(subtract(b, a), t))))
                    })
                    .collect(),
            ),
            Mode::Faces => {
                let (origin, direction) = camera.ray(pointer, view);
                drawn.hit(origin, direction).map(|hit| Element::Face(hit.face))
            }
        }
    }

    // Returns whether the selection changed, which is a step.
    pub fn click(&mut self, document: &mut Document, element: Option<Element>, extend: bool) -> bool {
        let before = document.snapshot();
        let mesh = &document.mesh;
        let picked = match element {
            Some(Element::Vertex(vertex)) => Selection::from_vertices(mesh, [vertex]),
            Some(Element::Edge(edge)) => Selection::from_edges(mesh, [edge]),
            Some(Element::Face(face)) => Selection::from_faces(mesh, [face]),
            None => Selection::new(),
        };
        document.selection = if extend {
            let already = match element {
                Some(Element::Vertex(vertex)) => document.selection.vertices.contains(&vertex),
                Some(Element::Edge(edge)) => document.selection.edges.contains(&edge),
                Some(Element::Face(face)) => document.selection.faces.contains(&face),
                None => false,
            };
            if already {
                self.without(document, element.unwrap())
            } else {
                document.selection.union(&picked, mesh, self.mode.select_mode())
            }
        } else {
            picked
        };
        document.commit("Select", before)
    }

    fn without(&self, document: &Document, element: Element) -> Selection {
        let mesh = &document.mesh;
        let selection = &document.selection;
        match element {
            Element::Vertex(vertex) => Selection::from_vertices(mesh, selection.vertices.iter().copied().filter(|other| *other != vertex)),
            Element::Edge(edge) => Selection::from_edges(mesh, selection.edges.iter().copied().filter(|other| *other != edge)),
            Element::Face(face) => Selection::from_faces(mesh, selection.faces.iter().copied().filter(|other| *other != face)),
        }
    }

    // In face mode, the loop of faces across the edge.
    pub fn select_loop(&mut self, document: &mut Document, edge: Edge, extend: bool) -> bool {
        let before = document.snapshot();
        let mesh = &document.mesh;
        let picked = if self.mode == Mode::Faces { Selection::face_loop(mesh, edge) } else { Selection::edge_loop(mesh, edge) };
        document.selection = if extend { document.selection.union(&picked, mesh, self.mode.select_mode()) } else { picked };
        document.commit("Select loop", before)
    }

    // With how far along the edge the point nearest the pointer is. Of edges as
    // near on screen, like one behind another, it's the one nearer the camera.
    pub fn nearest_edge(&self, document: &Document, camera: &Camera, view: Rect, pointer: Point, see_through: bool, drawn: Drawn) -> Option<(Edge, f32)> {
        let mesh = &document.mesh;
        let (_, toward) = camera.ray(pointer, view);
        let mut near: Vec<(f32, f32, Edge, f32, Vector3)> = document
            .edges()
            .iter()
            .filter_map(|&edge| {
                let [a, b] = edge.vertices().map(|vertex| mesh.position(vertex));
                let (distance, t) = segment_distance(pointer, camera.to_screen(a, view).0, camera.to_screen(b, view).0);
                let point = add(a, scale(subtract(b, a), t));
                (distance <= PICK_RADIUS * 2.0).then(|| (distance, dot(point, toward), edge, t, point))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        near.into_iter().find(|near| see_through || !drawn.hides(near.4, camera, view)).map(|(_, _, edge, t, _)| (edge, t))
    }

    pub fn select_box(&mut self, document: &mut Document, camera: &Camera, view: Rect, corners: (Point, Point), extend: bool, subtract: bool) {
        let before = document.snapshot();
        let area = Rect::from_corners(corners.0, corners.1);
        let mesh = &document.mesh;
        let inside: Vec<u32> = (0..mesh.positions.len() as u32).filter(|vertex| area.contains(camera.to_screen(mesh.position(*vertex), view).0)).collect();
        let boxed = match self.mode {
            Mode::Vertices => Selection::from_vertices(mesh, inside.iter().copied()),
            Mode::Edges => Selection::from_edges(mesh, document.edges().iter().copied().filter(|edge| edge.vertices().iter().all(|vertex| inside.contains(vertex)))),
            Mode::Faces => Selection::from_faces(mesh, (0..mesh.faces.len()).filter(|face| mesh.faces[*face].vertices.iter().all(|vertex| inside.contains(vertex)))),
        };
        let mode = self.mode.select_mode();
        document.selection = if subtract {
            let current = document.selection.in_mode(mesh, mode);
            match self.mode {
                Mode::Vertices => Selection::from_vertices(mesh, current.vertices.difference(&boxed.vertices).copied()),
                Mode::Edges => Selection::from_edges(mesh, current.edges.difference(&boxed.edges).copied()),
                Mode::Faces => Selection::from_faces(mesh, current.faces.difference(&boxed.faces).copied()),
            }
        } else if extend {
            document.selection.union(&boxed, mesh, mode)
        } else {
            boxed
        };
        document.commit("Select box", before);
    }

    // A press selects at once. If a drag turns it into a box, the step that the
    // selection made is taken back, so that the box selects from what was
    // selected before the press.
    pub fn press(&mut self, point: Point, step: Option<u64>) {
        self.press = Some((point, step));
        self.selecting_box = None;
    }

    pub fn drag(&mut self, document: &mut Document, point: Point) {
        let Some((start, step)) = &mut self.press else {
            return;
        };
        if self.selecting_box.is_none() {
            if start.distance(point) <= DRAG_THRESHOLD {
                return;
            }
            if let Some(version) = step.take() {
                document.withdraw(version);
            }
        }
        self.selecting_box = Some((*start, point));
    }

    pub fn release(&mut self) -> Option<(Point, Point)> {
        self.press = None;
        self.selecting_box.take()
    }

    pub fn pressing(&self) -> bool {
        self.press.is_some()
    }

    fn moving_vertices(document: &Document) -> Vec<u32> {
        document.selection.vertices.iter().copied().collect()
    }

    fn selection_normal(document: &Document) -> Vector3 {
        let mesh = &document.mesh;
        let mut faces: Vec<usize> = document.selection.faces.iter().copied().collect();
        if faces.is_empty() {
            faces = (0..mesh.faces.len()).filter(|face| mesh.faces[*face].vertices.iter().any(|vertex| document.selection.vertices.contains(vertex))).collect();
        }
        let sum = faces.iter().fold([0.0; 3], |sum, face| add(sum, mesh.face_area_vector(*face)));
        if length(sum) > 1e-9 { normalize(sum) } else { [0.0, 1.0, 0.0] }
    }

    pub fn begin(&mut self, document: &mut Document, kind: OperationKind, pointer: Point, camera: &Camera, view: Rect) -> bool {
        self.begin_from(document, kind, Axis::Free, pointer, camera, view, document.snapshot(), kind.name())
    }

    // Applies the edit at once, so that what it does from the start, like an
    // inset's walls, shows on the frame of the key.
    #[allow(clippy::too_many_arguments)]
    fn begin_from(&mut self, document: &mut Document, kind: OperationKind, axis: Axis, pointer: Point, camera: &Camera, view: Rect, restore: Snapshot, name: &str) -> bool {
        let vertices = Self::moving_vertices(document);
        if vertices.is_empty() || (kind == OperationKind::Inset && document.selection.faces.is_empty()) {
            self.message = Some(format!("{} needs a selection{}.", kind.name(), if kind == OperationKind::Inset { " of faces" } else { "" }));
            return false;
        }
        let pivot = document.mesh.center_of(vertices.iter().copied()).unwrap_or([0.0; 3]);
        let (pivot_screen, _) = camera.to_screen(pivot, view);
        let center = if pointer.distance(pivot_screen) < 20.0 { Point::new(pointer.x - 100.0, pointer.y) } else { pivot_screen };
        self.operation = Some(Operation {
            kind,
            axis,
            name: name.to_string(),
            start: pointer,
            center,
            pivot,
            normal: Self::selection_normal(document),
            restore,
            base: document.mesh.clone(),
            faces: document.selection.faces.iter().copied().collect(),
            vertices,
            amount: String::new(),
            applied: None,
        });
        self.message = None;
        // Lets go of a box that was being dragged out.
        self.release();
        self.update(document, pointer, false, camera, view);
        true
    }

    // Limits the edit to the axis, or frees it if it's limited to it already.
    pub fn constrain(&mut self, document: &mut Document, axis: Axis, camera: &Camera, view: Rect) {
        let Some(operation) = self.operation.as_mut().filter(|operation| operation.kind != OperationKind::Inset) else {
            return;
        };
        operation.axis = if operation.axis == axis { Axis::Free } else { axis };
        let (pointer, snap) = operation.applied.as_ref().map_or((operation.start, false), |applied| (applied.pointer, applied.snap));
        self.update(document, pointer, snap, camera, view);
    }

    // Does nothing if nothing that the edit depends on changed, as a new
    // version would remake what the view draws.
    pub fn update(&mut self, document: &mut Document, pointer: Point, snap: bool, camera: &Camera, view: Rect) {
        let Some(operation) = &mut self.operation else {
            return;
        };
        let applied = |version| Applied {
            pointer,
            snap,
            axis: operation.axis,
            camera: *camera,
            view,
            version,
        };
        if operation.applied.as_ref() == Some(&applied(document.version)) {
            return;
        }
        let mut mesh = operation.base.clone();
        let vertices = operation.vertices.iter().copied();
        let snap_to = |value: f32, step: f32| if snap { (value / step).round() * step } else { value };
        match operation.kind {
            OperationKind::Move => {
                let delta = pointer - operation.start;
                let offset = match axis_vector(operation.axis, operation.normal) {
                    None => {
                        let size = camera.pixel_size(view);
                        let world = add(scale(camera.right(), delta.x * size), scale(camera.up(), -delta.y * size));
                        world.map(|value| snap_to(value, 0.1))
                    }
                    Some(axis) => {
                        // The pointer's motion along the axis on screen.
                        let (tip, _) = camera.to_screen(add(operation.pivot, axis), view);
                        let along = tip - camera.to_screen(operation.pivot, view).0;
                        let pixels = along.x * along.x + along.y * along.y;
                        let amount = if pixels > 1.0 { (delta.x * along.x + delta.y * along.y) / pixels } else { 0.0 };
                        scale(axis, snap_to(amount, 0.1))
                    }
                };
                mesh.translate(vertices, offset);
                operation.amount = format!("{:.3}, {:.3}, {:.3}", offset[0], offset[1], offset[2]);
            }
            OperationKind::Rotate => {
                let angle = angle_of(pointer, operation.center) - angle_of(operation.start, operation.center);
                let angle = snap_to(angle.to_degrees(), 15.0).to_radians();
                let backward = camera.backward();
                let axis = match axis_vector(operation.axis, operation.normal) {
                    None => backward,
                    Some(axis) if dot(axis, backward) < 0.0 => scale(axis, -1.0),
                    Some(axis) => axis,
                };
                mesh.rotate(vertices, operation.pivot, axis, angle);
                operation.amount = format!("{:.1}°", angle.to_degrees());
            }
            OperationKind::Scale => {
                let initial = operation.start.distance(operation.center).max(1.0);
                let factor = snap_to(pointer.distance(operation.center) / initial, 0.1);
                match operation.axis {
                    Axis::Free => mesh.scale(vertices, operation.pivot, [factor; 3]),
                    Axis::X => mesh.scale(vertices, operation.pivot, [factor, 1.0, 1.0]),
                    Axis::Y => mesh.scale(vertices, operation.pivot, [1.0, factor, 1.0]),
                    Axis::Z => mesh.scale(vertices, operation.pivot, [1.0, 1.0, factor]),
                    Axis::Normal => mesh.transform(vertices, operation.pivot, &scaling_along(operation.normal, factor)),
                }
                operation.amount = format!("{factor:.3}");
            }
            OperationKind::Inset => {
                let initial = operation.start.distance(operation.center);
                let thickness = snap_to(((initial - pointer.distance(operation.center)) * camera.pixel_size(view)).max(0.0), 0.05);
                let selection = mesh.inset_region(operation.faces.iter().copied(), thickness);
                document.selection = selection;
                operation.amount = format!("{thickness:.3}");
            }
        }
        document.mesh = mesh;
        document.touch();
        operation.applied = Some(applied(document.version));
    }

    pub fn confirm(&mut self, document: &mut Document) {
        if let Some(operation) = self.operation.take() {
            document.commit(&operation.name, operation.restore);
        }
    }

    pub fn cancel(&mut self, document: &mut Document) {
        if let Some(operation) = self.operation.take() {
            document.restore(operation.restore);
        }
    }

    pub fn extrude(&mut self, document: &mut Document, pointer: Point, camera: &Camera, view: Rect) -> bool {
        let restore = document.snapshot();
        let selection = if !document.selection.faces.is_empty() {
            let faces: Vec<usize> = document.selection.faces.iter().copied().collect();
            document.mesh.extrude_faces(faces)
        } else if !document.selection.edges.is_empty() {
            let edges: Vec<Edge> = document.selection.edges.iter().copied().collect();
            document.mesh.extrude_edges(edges)
        } else {
            self.message = Some("Extrude needs faces or edges selected.".to_string());
            return false;
        };
        document.selection = selection;
        document.touch();
        let axis = if document.selection.faces.is_empty() { Axis::Free } else { Axis::Normal };
        self.begin_from(document, OperationKind::Move, axis, pointer, camera, view, restore, "Extrude")
    }

    pub fn inset(&mut self, document: &mut Document, pointer: Point, camera: &Camera, view: Rect) -> bool {
        self.begin(document, OperationKind::Inset, pointer, camera, view)
    }

    pub fn apply(&mut self, document: &mut Document, name: &str, edit: impl FnOnce(&mut Mesh, &Selection) -> Result<Selection, String>) {
        let before = document.snapshot();
        let selection = document.selection.clone();
        match edit(&mut document.mesh, &selection) {
            Ok(selection) => {
                document.selection = selection;
                document.commit(name, before);
                self.message = None;
            }
            Err(message) => {
                document.restore(before);
                self.message = Some(message);
            }
        }
    }

    pub fn delete(&mut self, document: &mut Document) {
        let mode = self.mode;
        self.apply(document, "Delete", |mesh, selection| {
            if !mode.has_selected(selection) {
                return Err("Delete needs a selection.".to_string());
            }
            Ok(match mode {
                Mode::Vertices => mesh.delete_vertices(selection.vertices.iter().copied()),
                Mode::Edges => mesh.delete_edges(selection.edges.iter().copied()),
                Mode::Faces => mesh.delete_faces(selection.faces.iter().copied()),
            })
        });
    }

    pub fn delete_only_faces(&mut self, document: &mut Document) {
        self.apply(document, "Delete faces", |mesh, selection| {
            if selection.faces.is_empty() {
                return Err("Delete faces needs faces selected.".to_string());
            }
            Ok(mesh.delete_only_faces(selection.faces.iter().copied()))
        });
    }

    pub fn fill(&mut self, document: &mut Document) {
        let mode = self.mode;
        self.apply(document, "Fill", |mesh, selection| {
            if mode == Mode::Edges && !selection.edges.is_empty() {
                mesh.fill(selection.edges.iter().copied())
            } else {
                mesh.make_face(selection.vertices.iter().copied())
            }
        });
    }

    pub fn merge(&mut self, document: &mut Document) {
        self.apply(document, "Merge at center", |mesh, selection| {
            if selection.vertices.len() < 2 {
                return Err("Merge needs two vertices or more selected.".to_string());
            }
            Ok(mesh.merge_at_center(selection.vertices.iter().copied()))
        });
    }

    pub fn subdivide(&mut self, document: &mut Document) {
        self.apply(document, "Subdivide", |mesh, selection| {
            if selection.faces.is_empty() {
                return Err("Subdivide needs faces selected.".to_string());
            }
            Ok(mesh.subdivide_faces(selection.faces.iter().copied()))
        });
    }

    pub fn flip(&mut self, document: &mut Document) {
        self.apply(document, "Flip normals", |mesh, selection| {
            if selection.faces.is_empty() {
                return Err("Flip needs faces selected.".to_string());
            }
            mesh.flip_faces(selection.faces.iter().copied());
            Ok(selection.clone())
        });
    }

    pub fn recalculate_normals(&mut self, document: &mut Document) {
        self.apply(document, "Recalculate normals", |mesh, selection| {
            let faces: Vec<usize> = if selection.faces.is_empty() { (0..mesh.faces.len()).collect() } else { selection.faces.iter().copied().collect() };
            mesh.recalculate_normals_outside(faces);
            Ok(selection.clone())
        });
    }

    pub fn crease(&mut self, document: &mut Document, sharpness: f32) {
        self.apply(document, "Crease", |mesh, selection| {
            if selection.edges.is_empty() {
                return Err("Crease needs edges selected.".to_string());
            }
            mesh.crease_edges(selection.edges.iter().copied(), sharpness);
            Ok(selection.clone())
        });
    }

    pub fn assign_paint(&mut self, document: &mut Document) {
        let paint = self.active_paint as u32;
        self.apply(document, "Paint", |mesh, selection| {
            if selection.faces.is_empty() {
                return Err("Paint needs faces selected.".to_string());
            }
            mesh.assign_material(selection.faces.iter().copied(), paint);
            Ok(selection.clone())
        });
    }

    // The whole stroke is one step.
    pub fn paint_at(&mut self, document: &mut Document, face: Option<usize>) {
        if self.painting.is_none() {
            self.painting = Some(document.snapshot());
        }
        if let Some(face) = face
            && document.mesh.faces.get(face).is_some_and(|painted| painted.material != self.active_paint as u32)
        {
            document.mesh.assign_material([face], self.active_paint as u32);
            document.touch();
        }
    }

    pub fn end_paint(&mut self, document: &mut Document) {
        if let Some(before) = self.painting.take() {
            document.commit("Paint", before);
        }
    }

    // The fraction is from the edge's smaller vertex.
    pub fn loop_cut(&mut self, document: &mut Document, edge: Edge, fraction: f32) {
        self.apply(document, "Loop cut", |mesh, _| mesh.loop_cut(edge, fraction));
        if self.message.is_none() {
            // Blender selects the cut's edges too.
            let mode = if self.mode == Mode::Faces { Mode::Edges } else { self.mode };
            self.mode = mode;
        }
    }

    pub fn preview_loop(document: &Document, edge: Edge, fraction: f32) -> Vec<[Vector3; 2]> {
        let mut mesh = document.mesh.clone();
        match mesh.loop_cut(edge, fraction) {
            Ok(selection) => selection
                .edges
                .iter()
                .map(|edge| {
                    let [a, b] = edge.vertices();
                    [mesh.position(a), mesh.position(b)]
                })
                .collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn add_primitive(&mut self, document: &mut Document, kind: Primitive) {
        let before = document.snapshot();
        let mut added = kind.make();
        let paint = self.active_paint as u32;
        for face in &mut added.faces {
            face.material = paint;
        }
        let offset = document.mesh.positions.len() as u32;
        let first_face = document.mesh.faces.len();
        document.mesh.positions.extend(added.positions);
        for face in added.faces {
            let vertices = face.vertices.iter().map(|vertex| vertex + offset).collect();
            document.mesh.add_face(vertices, face.material);
        }
        for (edge, sharpness) in added.creases {
            let [a, b] = edge.vertices();
            document.mesh.set_crease(Edge::new(a + offset, b + offset), sharpness);
        }
        document.selection = Selection::from_faces(&document.mesh, first_face..document.mesh.faces.len());
        document.commit(&format!("Add {}", kind.name()), before);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Primitive {
    Cube,
    Plane,
    Cylinder,
    Cone,
    Sphere,
    Torus,
}

impl Primitive {
    pub const ALL: [Primitive; 6] = [Primitive::Cube, Primitive::Plane, Primitive::Cylinder, Primitive::Cone, Primitive::Sphere, Primitive::Torus];

    pub fn name(self) -> &'static str {
        match self {
            Primitive::Cube => "Cube",
            Primitive::Plane => "Plane",
            Primitive::Cylinder => "Cylinder",
            Primitive::Cone => "Cone",
            Primitive::Sphere => "UV sphere",
            Primitive::Torus => "Torus",
        }
    }

    pub fn make(self) -> Mesh {
        match self {
            Primitive::Cube => primitives::cube(2.0),
            Primitive::Plane => primitives::plane([2.0, 2.0], [1, 1]),
            Primitive::Cylinder => primitives::cylinder(1.0, 2.0, 16, 1),
            Primitive::Cone => primitives::cone(1.0, 0.0, 2.0, 16),
            Primitive::Sphere => primitives::uv_sphere(1.0, 24, 12),
            Primitive::Torus => primitives::torus(1.0, 0.35, 24, 12),
        }
    }
}
