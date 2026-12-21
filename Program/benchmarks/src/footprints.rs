// What the programs and the libraries hold in memory, and what they churn
// through a frame or an edit. DirectWrite's layouts and Direct3D's resources
// are in heaps of their own, which memory.rs' allocator can't count, so the
// text benchmarks also give the private commit that they add.

use std::path::Path;

use graphics::{AdapterChoice, Gpu, Offscreen};
use gui_1::tokens::{BODY, SCALE, WINDOW_HEIGHT, WINDOW_WIDTH};
use gui_1::{Draw, Font, Fonts, Headless, Point, Program, Rect, TextStyle, Tree, Ui, Weight, Widget};
use polygon_mesh::{Mesh, Shading, primitives};

use crate::harness::Budget;
use crate::interface::{GameInput, Modeler, Racing, Showcase, Subject};
use crate::memory::{self, Report, Usage, Video};

// The most frames or runs that a benchmark counts: enough for whole numbers per
// run.
const FRAMES: usize = 200;
const RUNS: usize = 3;

fn veehiicuul() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../veehiicuul"))
}

// 1,152 quads.
fn torus() -> Mesh {
    primitives::torus(1.0, 0.3, 48, 24)
}

fn program<S: Subject>(subject: &S, budget: Budget) -> Vec<Usage> {
    let (start, mut app) = memory::held(&format!("memory/{}/start", subject.name()), "program", || subject.make());
    let note = format!("{} targets, {} instances", app.ui.targets().len(), app.ui.instance_count());
    let steady = memory::measure(&format!("memory/{}/frame/steady", subject.name()), "frame", budget, FRAMES, || {
        app.frame();
    });
    vec![start.with_note(note.clone()), steady.with_note(note)]
}

// The pointer crosses the page, which lays out new text and shows tooltips.
fn moving<S: Subject>(subject: &S, budget: Budget) -> Usage {
    let mut app = subject.make();
    let mut step = 0usize;
    memory::measure(&format!("memory/{}/frame/moving", subject.name()), "frame", budget, FRAMES, || {
        step += 1;
        let t = step as f32 * 0.017;
        let x = (t.sin() * 0.5 + 0.5) * WINDOW_WIDTH;
        let y = ((t * 0.7).cos() * 0.5 + 0.5) * WINDOW_HEIGHT;
        app.move_point(Point::new(x, y));
    })
    .with_note("1 frame an iteration")
}

// Counts only once the caches are full and the text cache has purged, so what's
// kept is a leak.
fn long(budget: Budget) -> Usage {
    let (warmup, frames) = if budget.iterations <= 1 { (2, 2) } else { (800, 1500) };
    let mut app = Headless::new(ui_showcase::showcase::Showcase::default());
    app.frames(warmup);
    memory::start();
    app.frames(frames);
    let counts = memory::stop();
    Usage::from_counts("memory/UiShowcase/frames/long", "frame", counts, frames as f64)
        .with_note(format!("{frames} frames after the first {warmup}"))
}

// A program whose widgets have a new name every frame. The interface keeps
// widgets' state by name, so this is what it never lets go of.
struct Churner {
    frame: u32,
    widgets: u32,
}

struct Remember {
    value: f32,
}

impl Widget<()> for Remember {
    fn kind(&self) -> &'static str {
        "Remember"
    }

    fn draw(&self, ctx: &mut Draw) {
        *ctx.memory::<f32>() = self.value;
    }
}

impl Program for Churner {
    type Message = ();

    fn title(&self) -> String {
        "Churner".to_string()
    }

    fn input(&self, _ui: &Ui) -> Vec<()> {
        // One message a frame, to count the frame.
        vec![()]
    }

    fn update(&mut self, _message: (), _ui: &mut gui_1::Context<()>) {
        self.frame += 1;
    }

    fn view(&self, _ui: &mut Ui) -> Tree<()> {
        let mut tree = Tree::new();
        for index in 0..self.widgets {
            let name = format!("Row {} {index}", self.frame);
            tree.add(&name, Rect::new(index as f32, 0.0, 1.0, 1.0), Remember { value: index as f32 });
        }
        tree
    }
}

fn churn(name: &str, budget: Budget) -> Usage {
    let frames = if budget.iterations <= 1 { 2 } else { 1500 };
    let widgets = 20;
    let mut app = Headless::new(Churner { frame: 0, widgets });
    app.frames(10);
    memory::start();
    app.frames(frames);
    let counts = memory::stop();
    Usage::from_counts(name, "frame", counts, frames as f64).with_note(format!("{widgets} new names a frame, {frames} frames"))
}

pub fn frames(budget: Budget) -> Report {
    let mut all = Vec::new();
    all.extend(program(&Showcase, budget));
    all.push(moving(&Showcase, budget));
    all.extend(program(&Modeler { levels: 0 }, budget));
    all.extend(program(&Modeler { levels: 4 }, budget));
    all.push(moving(&Modeler { levels: 4 }, budget));
    all.extend(program(&GameInput, budget));
    all.extend(program(&Racing, budget));
    all.push(long(budget));
    Report::of(all)
}

pub fn caches(budget: Budget) -> Report {
    let mut all = Vec::new();
    let (fonts, mut fonts_cache) = memory::held("memory/text/fonts", "cache", || Fonts::new().expect("DirectWrite couldn't start"));
    all.push(fonts.with_note("DirectWrite's factory and the system font collection"));

    // Each text in each style is a layout of its own in the cache.
    let count = if budget.iterations <= 1 { 4 } else { 2000 };
    let labels: Vec<String> = (0..count).map(|index| format!("Label number {index}")).collect();
    // The commit over the last three quarters of the layouts, which leaves out
    // the font files that the first ones load.
    let quarter = (count / 4).max(1);
    memory::start();
    for label in &labels[..quarter] {
        std::hint::black_box(fonts_cache.measure(label, BODY));
    }
    let first = memory::process_memory();
    for label in &labels[quarter..] {
        std::hint::black_box(fonts_cache.measure(label, BODY));
    }
    let counts = memory::stop();
    let committed = memory::process_memory().private_commit.saturating_sub(first.private_commit);
    all.push(
        Usage::from_counts("memory/text/layouts", "layout", counts, count as f64)
            .with_note(format!("{} B a layout of private commit, mostly DirectWrite's own", committed / (count - quarter).max(1) as u64)),
    );

    // The atlas's new pixels wait on the heap until a frame is drawn, which
    // none is here.
    let sizes = if budget.iterations <= 1 { 2 } else { 40 };
    let mut glyphs = 0usize;
    memory::start();
    for size in 0..sizes {
        let style = TextStyle::new(Font::Text, Weight::Regular, 8.0 + size as f32 * 0.125, 20.0);
        fonts_cache.quads("0123456789", style, None, Point::ZERO, &mut |_| glyphs += 1);
    }
    let counts = memory::stop();
    all.push(
        Usage::from_counts("memory/text/glyphs", "glyph", counts, glyphs as f64)
            .with_note(format!("{glyphs} glyphs at {sizes} sizes, with each size's layout, their pixels waiting for the renderer")),
    );

    // `begin_frame` purges layouts unused for 600 frames, on the 600th.
    let purges = if budget.iterations <= 1 { 1 } else { 601 };
    memory::start();
    for _ in 0..purges {
        fonts_cache.begin_frame();
    }
    let counts = memory::stop();
    all.push(
        Usage::from_counts("memory/text/purge", "purge", counts, 1.0)
            .with_note(format!("{count} layouts let go of after 600 frames")),
    );
    drop(fonts_cache);

    all.push(churn("memory/ui/memory/new-names", budget));
    Report::of(all)
}

pub fn libraries(budget: Budget) -> Report {
    let mut all = Vec::new();
    let torus = torus();
    let (mesh, subdivided) = memory::held("memory/mesh/torus/2", "mesh", || torus.catmull_clark(2).mesh);
    let faces = subdivided.face_count();
    let vertices = subdivided.positions.len();
    let a_quad = |usage: Usage, what: &str| {
        let bytes = usage.kept as f64 / faces as f64;
        usage.with_note(format!("{faces} quads, {what}, {bytes:.0} B a quad"))
    };
    all.push(a_quad(mesh, &format!("{vertices} vertices")));
    all.push(
        memory::measure("memory/mesh/catmull-clark/torus/2", "subdivide", budget, RUNS, || {
            std::hint::black_box(torus.catmull_clark(2));
        })
        .with_note(format!("{} quads in, {faces} out", torus.face_count())),
    );
    let (topology, built) = memory::held("memory/mesh/topology", "topology", || subdivided.topology());
    let edges = built.edges().len();
    all.push(a_quad(topology, &format!("{edges} edges")));
    drop(built);
    all.push(
        memory::measure("memory/mesh/triangulate/smooth", "triangulate", budget, RUNS, || {
            std::hint::black_box(subdivided.triangulate(Shading::Smooth { angle: std::f32::consts::PI }));
        })
        .with_note(format!("{faces} quads, with the topology built again inside")),
    );
    let (triangles, drawn) = memory::held("memory/mesh/triangles", "triangles", || subdivided.triangulate(Shading::Flat));
    all.push(triangles.with_note(format!("{} triangles, {} vertices", drawn.indices.len() / 3, drawn.vertices.len())));
    drop(drawn);

    for name in ["SlopeCar", "BigCone"] {
        let path = veehiicuul().join("Models").join(format!("{name}.glb"));
        let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("Couldn't read {}: {error}", path.display()));
        let (usage, model) = memory::held(&format!("memory/gltf/{name}"), "model", || gltf::parse(&bytes).expect("a model"));
        all.push(usage.with_note(format!("{} KB on disk, {} triangles", bytes.len() / 1024, model.indices.len() / 3)));
        drop(model);
    }

    let path = veehiicuul().join("Scenes").join("Ribeye.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("Couldn't read {}: {error}", path.display()));
    let (usage, value) = memory::held("memory/json/scene", "parse", || json::parse(&text).expect("a scene"));
    all.push(usage.with_note(format!("{} KB of text", text.len() / 1024)));
    drop(value);
    all.push(
        memory::measure("memory/json/parse/scene", "parse", budget, RUNS, || {
            std::hint::black_box(json::parse(&text).expect("a scene"));
        })
        .with_note(format!("{} KB of text", text.len() / 1024)),
    );
    Report::of(all)
}

// What each program's drawing adds to the GPU memory of an idle device with the
// frame's target, including what the driver keeps for it.
pub fn video(_budget: Budget) -> Report {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).expect("a GPU");
    let mut video = Vec::new();
    let empty = gpu.video_memory().expect("the GPU's memory");
    video.push(Video {
        name: "memory/gpu/device".to_string(),
        local: empty[0].used,
        non_local: empty[1].used,
        note: format!("{} MiB of budget", empty[0].budget / (1024 * 1024)),
    });
    let (width, height) = ((WINDOW_WIDTH * SCALE) as u32, (WINDOW_HEIGHT * SCALE) as u32);
    let mut target = Offscreen::new(&gpu, width, height, [0.0; 4]).expect("an offscreen target");
    let base = gpu.video_memory().expect("the GPU's memory");
    video.push(Video {
        name: "memory/gpu/target".to_string(),
        local: base[0].used - empty[0].used,
        non_local: base[1].used.saturating_sub(empty[1].used),
        note: format!("{width} x {height} target, over an idle device"),
    });
    video.push(drawn(&Showcase, &mut gpu, &mut target));
    video.push(drawn(&Modeler { levels: 4 }, &mut gpu, &mut target));
    video.push(drawn(&GameInput, &mut gpu, &mut target));
    video.push(drawn(&Racing, &mut gpu, &mut target));
    Report { heap: Vec::new(), video }
}

fn drawn<S: Subject>(subject: &S, gpu: &mut Gpu, target: &mut Offscreen) -> Video {
    gpu.flush().expect("an idle GPU");
    let before = gpu.video_memory().expect("the GPU's memory");
    let mut app = subject.make();
    let frame = target.begin().expect("a frame");
    app.record(gpu, &frame).expect("the frame recorded");
    let fence = target.submit(gpu, frame).expect("the frame submitted");
    gpu.wait_for(fence).expect("the frame drawn");
    let after = gpu.video_memory().expect("the GPU's memory");
    drop(app);
    gpu.flush().expect("an idle GPU");
    let freed = after[0].used.saturating_sub(gpu.video_memory().expect("the GPU's memory")[0].used);
    Video {
        name: format!("memory/gpu/{}", subject.name()),
        local: after[0].used.saturating_sub(before[0].used),
        non_local: after[1].used.saturating_sub(before[1].used),
        note: format!("{:.1} MiB given back when it went", freed as f64 / (1024.0 * 1024.0)),
    }
}
