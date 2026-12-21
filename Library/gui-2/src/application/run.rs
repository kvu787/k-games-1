// The main loop of every GUI program. It reads the input only once a frame can
// be presented, so that the input is as fresh as it can be.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Instant;

use graphics::{AdapterChoice, Gpu, Image, PresentStep, Presenter, Readback, write_png};
use windows_bindings_raw::{ATTACH_PARENT_PROCESS, AttachConsole, HMONITOR};

use crate::application::performance::{Frame, Performance};
use crate::application::program::{Arguments, Notice, Options, Program, Startup};
use crate::application::reflex::{ReflexPacer, capped_rate};
use crate::application::settings::Settings;
use crate::core::interface::{Environment, Interface, Request};
use crate::design::tokens::SCALE;
use crate::drawing::geometry::Size;
use crate::drawing::renderer::Renderer;
use crate::input::events::FrameInput;
use crate::input::reader::{InputReader, WindowState};
use crate::platform::input_devices::Devices;
use crate::platform::window::Window;
use crate::testing::script::{Script, ScriptFrame, ScriptRunner};
use crate::widgets::shell::unsupported_setup;

// Runs the program that `create` makes until its window closes or its script
// ends. Windows drops what a process writes to a console that it isn't attached
// to, and a program has none, so it says what's wrong in its parent's.
pub fn run<P: Program>(options: Options, create: impl FnOnce(&mut Startup) -> Result<P, String>) -> ExitCode {
    match run_program(&options, create) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            unsafe {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
            eprintln!("{}: {message}", options.name);
            ExitCode::FAILURE
        }
    }
}

pub fn state<P: Program>(program: &P, ui: &Interface) -> json::Value {
    let mut members = match program.state() {
        json::Value::Object(members) => members,
        json::Value::Null => Vec::new(),
        other => vec![("Program".to_string(), other)],
    };
    members.push(("Interface".to_string(), ui.state()));
    json::Value::Object(members)
}

fn run_program<P: Program>(options: &Options, create: impl FnOnce(&mut Startup) -> Result<P, String>) -> Result<(), String> {
    let arguments = Arguments::parse(std::env::args().skip(1), options.arguments)?;
    let folder = PathBuf::from(options.folder);
    let data_folder = arguments.output.clone().unwrap_or_else(|| folder.clone());
    if let Some(output) = &arguments.output {
        std::fs::create_dir_all(output).map_err(|error| format!("Couldn't make the folder {}: {error}", output.display()))?;
    }
    let mut source = Source::open(&arguments, options.gamepad, &data_folder)?;
    let scripted = matches!(source, Source::Script { .. });

    let mut startup = Startup::new(Settings::load(&folder.join("Settings.json")), &data_folder, scripted);
    startup.arguments = arguments.own.clone();
    startup.devices = source.devices();
    let common = startup.common.clone();
    let displays = displays::enumerate().map_err(|error| format!("Couldn't find the displays: {error}"))?;
    let display = displays::find(&displays, &arguments.display)?;

    let mut ui = Interface::load()?;
    // Without input there's no input latency, so the ETW session, which every
    // process's presents go through, isn't started.
    ui.performance = Some(match &source {
        Source::Script { .. } => Performance::without_latency("none in a scripted run"),
        Source::User { devices: None, .. } => Performance::without_latency("none without input"),
        Source::User { .. } => Performance::measure(options.name),
    });
    let mut program = create(&mut startup)?;
    ui.notices = startup.take_notices();
    if !scripted && let Err(error) = startup.settings.write_if_missing() {
        ui.notices.push(Notice {
            title: "Settings.json".to_string(),
            message: format!("Couldn't write it: {error}."),
        });
    }

    let mice = matches!(source, Source::User { devices: Some(_), .. });
    let mut window = Window::create(&program.title(), display.monitor, mice).map_err(|error| format!("Couldn't open the window: {error}"))?;
    // Before the window has focus, so that it keeps the cursor that way from
    // the start.
    window.set_cursor_mode(common.cursor);
    // NVIDIA asks that Streamline starts before the swap chain.
    let mut gpu = Gpu::with_streamline(AdapterChoice::Monitor(window.monitor())).map_err(|error| format!("Couldn't start Direct3D 12 with NVIDIA Streamline: {error}"))?;
    let (width, height) = window.client_size();
    // What's made last is dropped first: the presenter waits for the GPU to
    // finish the last frame before the renderer's buffers and the program's
    // resources go.
    let mut renderer = Renderer::new(&mut gpu, &ui.fonts, &ui.pointer_sprite).map_err(|error| format!("Couldn't make the renderer: {error}"))?;
    let mut presenter = Presenter::new(&gpu, window.hwnd(), width, height).map_err(|error| format!("Couldn't make the swap chain: {error}"))?;
    program.prepare(&mut gpu).map_err(|error| format!("Couldn't prepare to draw: {error}"))?;
    let refresh_rate = display
        .refresh_rate
        .ok_or_else(|| format!("Couldn't start NVIDIA Reflex: the refresh rate of the display {}, which its cap comes from, isn't known.", display.identifier))?;
    let boost = arguments.reflex_boost.unwrap_or(common.reflex_boost);
    let mut reflex = gpu
        .reflex()
        .and_then(|reflex| ReflexPacer::new(reflex, capped_rate(refresh_rate), boost))
        .map_err(|error| format!("Couldn't start NVIDIA Reflex: {error}"))?;
    window.set_ping_message(reflex.ping_message());
    ui.environment = Environment {
        gpu: gpu.name.clone(),
        display: display.identifier.clone(),
        display_name: display.name.clone(),
        cursor_mode: common.cursor,
        reflex_boost: boost,
        scripted,
    };
    let mut title = program.title();
    window.show(!arguments.no_activate);

    let mut problems = Vec::new();
    loop {
        if !window.pump() {
            break;
        }
        // A minimized window's client area is off the screen.
        if !window.minimized() && window.take_setup_changed() {
            problems = window.setup_problems();
            // The refresh rate may have changed with the display's mode.
            if let Some(rate) = monitor_refresh_rate(window.monitor()) {
                reflex.set_rate(capped_rate(rate));
            }
        }
        // Before the loop waits while minimized, so that losing focus lets the
        // cursor go at once.
        window.check_focus();
        // A minimized window's input waits too, for the first frame after it's
        // restored.
        let (width, height) = window.client_size();
        let minimized = !scripted && (window.minimized() || width == 0 || height == 0);
        if minimized {
            window.wait();
            continue;
        }
        if (width, height) != presenter.size() {
            presenter.resize(&mut gpu, width, height).map_err(|error| format!("Couldn't resize the swap chain: {error}"))?;
        }
        if !presenter.poll_ready(&gpu) {
            presenter.wait_ready(&gpu, 100).map_err(|error| format!("Couldn't wait for the GPU: {error}"))?;
            continue;
        }
        reflex.start();
        // After Reflex's sleep, during which the ping most often comes, with
        // the input that this frame reads next.
        if window.take_ping() {
            reflex.pinged();
        }
        reflex.check().map_err(reflex_failed)?;

        // All of a frame's input is read in the cursor's mode that the last
        // frame left the window in.
        let input = source.read(&mut window, &ui, &mut program)?;
        ui.keeps_cursor = window.keeps_cursor();
        let (width, height) = presenter.size();
        let size = Size::new((width / SCALE) as f32, (height / SCALE) as f32);
        if problems.is_empty() {
            ui.frame(&mut program, &input.frame, Vec::new(), size);
        } else {
            ui.frame_of(&unsupported_setup(&problems), &input.frame, size);
        }
        // The window takes on the frame's cursor mode before the frame is
        // presented. Windows' cursor shows at the pointer as it switches, or as
        // it's let go of.
        if let Some(at) = ui.pointer() {
            window.set_pointer(at);
        }
        window.set_cursor_mode(ui.cursor_mode());
        // For the next frame: this one has slept already.
        reflex.set_boost(ui.reflex_boost());
        let mut closed = false;
        for request in std::mem::take(&mut ui.requests) {
            match request {
                Request::Close => closed = true,
            }
        }
        // A scripted run draws and checks the frame that closes first.
        if input.quit || (closed && input.script.is_none()) {
            return finish(&mut gpu, source);
        }
        if program.title() != title {
            title = program.title();
            window.set_title(&title);
        }

        let capture = input.script.as_ref().is_some_and(|script| !script.captures.is_empty());
        reflex.simulated();
        let image = draw(&mut gpu, &mut presenter, &mut renderer, &mut ui, &mut program, problems.is_empty(), capture, |step| reflex.presenting(step))?;
        reflex.check().map_err(reflex_failed)?;
        if let Some(performance) = &mut ui.performance {
            performance.presented(Frame {
                inputs: input.input_times,
                present: presenter.present_time(),
            });
        }
        gpu.report_messages();
        if let Some(script) = input.script
            && source.check(script, image, closed, || state(&program, &ui))?
        {
            break;
        }
    }
    finish(&mut gpu, source)
}

fn reflex_failed(error: String) -> String {
    format!("NVIDIA Reflex failed: {error}")
}

fn monitor_refresh_rate(monitor: HMONITOR) -> Option<f64> {
    let displays = displays::enumerate().ok()?;
    displays.iter().find(|display| display.monitor == monitor).and_then(|display| display.refresh_rate)
}

#[allow(clippy::too_many_arguments)]
fn draw<P: Program>(gpu: &mut Gpu, presenter: &mut Presenter, renderer: &mut Renderer, ui: &mut Interface, program: &mut P, with_program: bool, capture: bool, mark: impl FnMut(PresentStep)) -> Result<Option<Image>, String> {
    let target = presenter.begin().map_err(|error| format!("Couldn't begin a frame: {error}"))?;
    unsafe { target.clear([1.0; 4]) };
    if with_program {
        program.render(gpu, &target).map_err(|error| format!("Couldn't draw the frame: {error}"))?;
    }
    renderer.draw(gpu, &target, &ui.draw).map_err(|error| format!("Couldn't draw the interface: {error}"))?;
    let readback = if capture { Some(unsafe { Readback::record(&gpu.device, &target) }.map_err(|error| format!("Couldn't capture the frame: {error}"))?) } else { None };
    let fence = presenter.present_marked(gpu, target, mark).map_err(|error| format!("Couldn't present: {error}"))?;
    readback.map(|readback| readback.read(gpu, fence).map_err(|error| format!("Couldn't read the frame back: {error}"))).transpose()
}

// The presenter waits for the GPU as it's dropped too, but can't say so when
// the wait fails.
fn finish(gpu: &mut Gpu, source: Source) -> Result<(), String> {
    gpu.flush().map_err(|error| format!("Couldn't wait for the GPU: {error}"))?;
    match source {
        Source::Script { runner, .. } if !runner.failures.is_empty() => Err(format!("The script's expectations weren't met:\n{}", runner.failures.join("\n"))),
        Source::Script { frame, .. } => {
            println!("The script passed, in {frame} frames.");
            Ok(())
        }
        Source::User { .. } => Ok(()),
    }
}

enum Source {
    User {
        // None with --no-input.
        devices: Option<Rc<RefCell<Devices>>>,
        reader: Box<InputReader>,
        // When the last frame read its input.
        last: Option<Instant>,
    },
    Script {
        runner: ScriptRunner,
        // The next frame's.
        frame: u64,
        folder: PathBuf,
    },
}

struct Input {
    frame: FrameInput,
    quit: bool,
    // When GameInput got each reading that the frame took.
    input_times: Vec<i64>,
    script: Option<ScriptFrame>,
}

impl Source {
    // Every program needs GameInput installed, even when it doesn't read it.
    fn open(arguments: &Arguments, gamepad: bool, folder: &Path) -> Result<Source, String> {
        if let Some(path) = &arguments.script {
            let script = Script::load(path)?;
            game_input::installation::installed_runtime()?;
            return Ok(Source::Script {
                runner: ScriptRunner::new(script),
                frame: 0,
                folder: folder.to_path_buf(),
            });
        }
        let devices = if arguments.no_input {
            game_input::installation::installed_runtime()?;
            None
        } else {
            Some(Rc::new(RefCell::new(Devices::new()?)))
        };
        Ok(Source::User {
            devices,
            reader: Box::new(InputReader::new(gamepad)),
            last: None,
        })
    }

    fn devices(&self) -> Option<Rc<RefCell<Devices>>> {
        match self {
            Source::User { devices, .. } => devices.clone(),
            Source::Script { .. } => None,
        }
    }

    fn read<P: Program>(&mut self, window: &mut Window, ui: &Interface, program: &mut P) -> Result<Input, String> {
        let state = WindowState::take(window);
        match self {
            Source::User { devices, reader, last } => {
                if let Some(devices) = devices {
                    devices.borrow_mut().read(&state.focus_changes);
                }
                let read = reader.frame(devices.as_ref().map(|devices| devices.borrow()).as_deref(), &state);
                let now = Instant::now();
                let delta = last.replace(now).map_or(0.0, |last| (now - last).as_secs_f64());
                Ok(Input {
                    frame: FrameInput { delta, events: read.events },
                    quit: read.quit,
                    input_times: read.input_times,
                    script: None,
                })
            }
            Source::Script { runner, frame, .. } => {
                let number = *frame;
                *frame += 1;
                let script = runner.frame(number, ui)?;
                for step in &script.program_steps {
                    program.script(step).map_err(|error| format!("Frame {number}: Program step: {error}"))?;
                }
                Ok(Input {
                    frame: FrameInput {
                        delta: if number == 0 { 0.0 } else { runner.frame_time() },
                        events: script.events.clone(),
                    },
                    quit: false,
                    input_times: Vec::new(),
                    script: Some(script),
                })
            }
        }
    }

    // Returns whether the script is done.
    fn check(&mut self, script: ScriptFrame, image: Option<Image>, closed: bool, state: impl FnOnce() -> json::Value) -> Result<bool, String> {
        let Source::Script { runner, frame, folder } = self else {
            return Ok(false);
        };
        let number = *frame - 1;
        let state = state();
        if let Some(image) = image {
            for name in &script.captures {
                save_capture(folder, name, &image, &state)?;
            }
        }
        Ok(runner.end_frame(number, &script, &state, closed))
    }
}

fn save_capture(folder: &Path, name: &str, image: &Image, state: &json::Value) -> Result<(), String> {
    let png = folder.join(format!("{name}.png"));
    write_png(&png, image).map_err(|error| format!("Couldn't write {}: {error}", png.display()))?;
    let path = folder.join(format!("{name}.json"));
    std::fs::write(&path, state.to_json() + "\n").map_err(|error| format!("Couldn't write {}: {error}", path.display()))
}
