// The main loop of every GUI program, built for the lowest input latency:
//
// 1. Handle the window's messages, without waiting.
// 2. Go on handling them until the presenter is ready: the GPU has finished
//    the last frame, and DXGI's queue has room.
// 3. Only then read the input, from GameInput, build the frame's interface
//    with the newest of it, draw the frame, and present it.
//
// So the input that a frame shows is as fresh as it can be when the frame
// reaches the screen. While the window is minimized, the loop waits for
// messages instead, which stops it drawing.
//
// Programs start with the cursor's mode that their Settings.json says, in
// borderless fullscreen, the one supported setup.
//
// Frames always present with vertical sync: at the screen's refreshes, or
// with G-SYNC, as soon as the display is ready for them, and never tearing.
// DXGI's queue has room again only once the last frame has gone to the
// screen. In a run in the foreground, a frame pacer starts each frame, at
// NVIDIA's cap for G-SYNC, 115 frames a second at the 119.998 Hz that Windows
// says the 120 Hz displays here run at (see Documentation/FramePacer.md):
//
// - KGames' starts each frame a fixed time after DXGI said that the last got
//   to the screen: the cap's interval, 8.70 ms, less 0.9 ms, the longest that
//   a frame takes to get there, and 0.1 ms more, 7.70 ms (see
//   application/pacer.rs). The loop waits for DXGI's frame latency waitable
//   object, waking for messages, then sleeps until the frame's time on a
//   high-resolution waitable timer, and spins its last 1.5 ms, without
//   handling messages, then waits for DXGI and the GPU too, which are ready
//   by then unless a frame is late. Each frame gets to NVIDIA's limiter at
//   the cap a little before it can let it go, and the limiter lets it go at
//   its interval, so frames come at the cap.
// - NVIDIA Reflex's waits for DXGI and the GPU, as without a pacer, then has
//   NVIDIA's driver hold the thread in Streamline's slReflexSleep, without
//   handling messages, until the frame can start late enough that it doesn't
//   wait for the limiter after it reads its input, with Reflex's low latency
//   mode on at the cap (see application/reflex.rs). A run that can pace
//   starts NVIDIA Streamline, for Reflex, before its swap chain, whose
//   frames then present through Streamline's proxies (see Library/streamline).
//
// Every run starts with KGames' pacer, and Ctrl+Shift+Alt+F9 switches to the
// next: from KGames' to Reflex's, to none, and back to KGames'. The frame
// that it's pressed in has started already, so the PerfBar says the new one
// from that frame, and the new one starts the next. KGames' pacer starts
// again, with the next frame at once, as after the window was minimized.
// Without a pacer, or in a scripted or --no-activate run, or on a display
// whose refresh rate isn't known, the loop waits for DXGI and messages
// instead, without spinning, at most a frame a refresh, and with G-SYNC,
// NVIDIA's limiter holds each frame in Present until its cap lets it go.
//
// Ctrl+Shift+Alt+F12 quits at once, and so does the taskbar's Close, which
// sends WM_CLOSE, without asking the program, whether the window is
// minimized, shows the error page, or neither.
//
// Ctrl+Shift+Alt+F11 switches between the pointer that the frames draw,
// which GameInput's mice move, and Windows' cursor, which Windows moves and
// draws, and which the pointer follows (see platform/cursor.rs). The frame
// that it's pressed in is drawn in the new mode, which the window takes on
// before the frame is presented, and the next frame's input is read in it:
// each frame's input is read in one mode (see input/reader.rs).
//
// The PerfBar's buttons do the same two things: they switch the cursor's
// mode, and quit (see core/interface.rs).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Instant;

use displays::Display;
use graphics::{AdapterChoice, Gpu, Image, PresentStep, Presenter, Readback, write_png};
use windows_api_raw::{ATTACH_PARENT_PROCESS, AttachConsole, HMONITOR};

use crate::application::pacer::{FramePacer, Pace, Pacer, WaitTimer, capped_rate, spin_until, takes_frames_directly};
use crate::application::performance::{Frame, Performance};
use crate::application::program::{Arguments, Notice, Options, Program, Startup};
use crate::application::reflex::ReflexPacer;
use crate::application::settings::Settings;
use crate::core::interface::{Environment, Interface, Request};
use crate::drawing::geometry::Size;
use crate::drawing::renderer::Renderer;
use crate::input::events::FrameInput;
use crate::input::reader::{InputReader, WindowState};
use crate::platform::clock;
use crate::platform::input_devices::Devices;
use crate::platform::window::Window;
use crate::testing::script::{Script, ScriptFrame, ScriptRunner};
use crate::widgets::shell::unsupported_setup;

// Runs the program that `create` makes until its window closes or its script
// ends. If it can't start, or a script's expectation isn't met, it says why
// on standard error and exits with a failure. A program has a window, and no
// console, so it attaches to the console of the process that started it, if
// it has one, like cargo's in HumanRun.cmd's window, first: Windows drops
// what a process writes to a console that it isn't attached to, even with
// the console's handle that it was given. Standard error that goes to a file
// or a pipe, like a test's, stays as it is.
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

// The program's state with the interface's, as scripts save and check it.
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

    // The settings that every program has, then, in `create`, the program's
    // own.
    let mut startup = Startup::new(Settings::load(&folder.join("Settings.json")), &data_folder, scripted);
    startup.arguments = arguments.own.clone();
    startup.devices = source.devices();
    let common = startup.common.clone();
    let displays = displays::enumerate().map_err(|error| format!("Couldn't find the displays: {error}"))?;
    let display = choose_display(&displays, &arguments, &mut startup)?;

    // The interface, with the PerfBar along the top of the window, and the
    // input latency to the screen, which a scripted run has no input for, nor
    // a run without input, which then also doesn't start the ETW session that
    // every process's presents would go through.
    let mut ui = Interface::load()?;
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

    // Whether the frames read GameInput's mice, which move the pointer, and
    // so whether the window keeps Windows' cursor while it has focus: not
    // with a script's input, or without input.
    let mice = matches!(source, Source::User { devices: Some(_), .. });
    let mut window = Window::create(&program.title(), display.monitor, mice).map_err(|error| format!("Couldn't open the window: {error}"))?;
    // In the cursor's mode that the Cursor setting says, before the window
    // has focus, so that it keeps the cursor that way from the start.
    window.set_cursor_mode(common.cursor);
    // In a run in the foreground, the pacers keep frames to NVIDIA's cap for
    // the display's refresh rate, which changes with the display's mode. The
    // display must have G-SYNC on, and NVIDIA's settings be the ones that
    // Documentation/FramePacer.md says, which nothing here checks. Reflex's
    // pacer needs NVIDIA Streamline, which starts with the GPU, before the
    // swap chain. Without Reflex, Reflex's pacer paces nothing, and a notice
    // says why.
    let can_pace_run = !scripted && !arguments.no_activate;
    let choice = AdapterChoice::Monitor(window.monitor());
    let mut no_reflex = None;
    let gpu = if can_pace_run {
        Gpu::with_streamline(choice).or_else(|error| {
            no_reflex = Some(format!("NVIDIA Streamline didn't start: {error}"));
            Gpu::new(choice)
        })
    } else {
        Gpu::new(choice)
    };
    let mut gpu = gpu.map_err(|error| format!("Couldn't start Direct3D 12: {error}"))?;
    let (width, height) = window.client_size();
    // The renderer before the presenter: what's made last goes first, and
    // the presenter waits for the GPU to finish the last frame as it goes,
    // before the renderer's buffers and the program's resources go. The
    // presenter's frames wait for vertical sync, as it starts.
    let mut renderer = Renderer::new(&mut gpu, &ui.fonts, &ui.pointer_sprite).map_err(|error| format!("Couldn't make the renderer: {error}"))?;
    let mut presenter = Presenter::new(&gpu, window.hwnd(), width, height).map_err(|error| format!("Couldn't make the swap chain: {error}"))?;
    program.prepare(&mut gpu).map_err(|error| format!("Couldn't prepare to draw: {error}"))?;
    let mut refresh_rate = display.refresh_rate;
    let mut pacer = refresh_rate.filter(|_| can_pace_run).and_then(|rate| Pacer::new(capped_rate(rate)));
    let wait_timer = can_pace_run
        .then(WaitTimer::new)
        .transpose()
        .map_err(|error| format!("Couldn't make the wait timer: {error}"))?;
    let mut reflex = None;
    if can_pace_run {
        match no_reflex.map_or_else(|| gpu.reflex().and_then(ReflexPacer::new), Err) {
            Ok(started) => {
                window.set_ping_message(started.ping_message());
                reflex = Some(started);
            }
            Err(error) => ui.notices.push(reflex_notice(&format!("It didn't start, so its frame pacer paces nothing. {error}"))),
        }
    }
    ui.environment = Environment {
        gpu: gpu.name.clone(),
        display: display.identifier.clone(),
        display_name: display.name.clone(),
        pacer_rate: pacer.as_ref().map(Pacer::rate),
        reflex: reflex.is_some(),
        frame_pacer: FramePacer::default(),
        cursor_mode: common.cursor,
        scripted,
    };
    let mut title = program.title();
    window.show(!arguments.no_activate);

    let mut problems = Vec::new();
    loop {
        // WM_CLOSE, like the taskbar's Close, quits at once.
        if !window.pump() {
            break;
        }
        // Not while minimized, whose client area is off the screen: the
        // setup is checked again once the window is restored.
        if !window.minimized() && window.take_setup_changed() {
            problems = window.setup_problems();
            if can_pace_run {
                let rate = monitor_refresh_rate(window.monitor());
                if rate != refresh_rate {
                    refresh_rate = rate;
                    pacer = rate.and_then(|rate| Pacer::new(capped_rate(rate)));
                    ui.environment.pacer_rate = pacer.as_ref().map(Pacer::rate);
                    if let Some(performance) = &mut ui.performance {
                        performance.clear_late();
                    }
                }
            }
        }
        // Focus, and Windows' cursor with it, on every pass, whatever woke
        // the loop, before it waits while minimized, so that losing focus
        // lets the cursor go at once.
        window.check_focus();
        // A minimized window runs no frames, and waits for messages. Its
        // input waits too: what came meanwhile, like losing focus as it
        // minimized, goes to the program in the first frame after it's
        // restored. GameInput stops gamepads' motors without focus itself.
        let (width, height) = window.client_size();
        let minimized = !scripted && (window.minimized() || width == 0 || height == 0);
        if minimized {
            if let Some(pacer) = &mut pacer {
                pacer.restart();
            }
            window.wait();
            continue;
        }
        if (width, height) != presenter.size() {
            presenter.resize(&mut gpu, width, height).map_err(|error| format!("Couldn't resize the swap chain: {error}"))?;
            if let Some(pacer) = &mut pacer {
                pacer.restart();
            }
        }
        // The frame pacer that the frame starts with. NVIDIA's driver keeps
        // the frames' latency low, at the cap, while Reflex's is switched on,
        // and Reflex is off otherwise, as it starts, so that the driver holds
        // frames as it does without Reflex.
        let frame_pacer = ui.frame_pacer();
        if let Some(reflex) = &mut reflex {
            reflex.set_rate(ui.environment.pacer_rate.filter(|_| frame_pacer == FramePacer::Reflex));
        }
        stop_reflex_on_failure(&mut reflex, &mut ui);
        // KGames' pacer first. The loop waits until DXGI says that the last
        // frame is on the screen, waking for messages, and the pacer hears
        // when, for the next frame's time. That's while the display takes
        // the frames directly, like with G-SYNC for full screen. While
        // Windows composes them, at the display's fixed refreshes, a frame
        // gets to the screen at the next refresh, whenever the driver let it
        // go, and the next frame is due the cap's interval after the last
        // one's time instead. Then the loop sleeps until the frame's last
        // 1.5 ms, waking for messages, spins that on the clock alone, and
        // starts the frame.
        let kgames = frame_pacer == FramePacer::KGames;
        if let Some(pacer) = pacer.as_mut().filter(|_| kgames) {
            let directly = || {
                let mode = ui.performance.as_ref().map(|performance| performance.summary().mode);
                takes_frames_directly(mode, window.focused() && problems.is_empty())
            };
            match pacer.pace(clock::now(), directly) {
                Pace::WaitForScreen => {
                    let shown = presenter.wait_shown(100);
                    pacer.heard(shown, clock::now());
                    continue;
                }
                Pace::Sleep(until) => {
                    if let Some(timer) = &wait_timer {
                        timer.wait_until_or_message(until);
                    }
                    continue;
                }
                Pace::Spin(until) => spin_until(until),
                Pace::Start => {}
            }
        }
        if !presenter.poll_ready(&gpu) {
            // The loop waits for the GPU and DXGI instead of spinning, which
            // ends as soon as a frame can begin, or a message comes: with
            // KGames' pacer, that's a late frame.
            presenter.wait_ready(&gpu, 100).map_err(|error| format!("Couldn't wait for the GPU: {error}"))?;
            continue;
        }
        // With Reflex's pacer, NVIDIA's driver holds the thread until the
        // frame should start, once the GPU and DXGI are ready, and the frame
        // marks where it is from then on. Messages that come meanwhile wait
        // for the frame.
        let mut reflex_frame = reflex.as_mut().filter(|reflex| reflex.paces());
        if let Some(reflex) = &mut reflex_frame {
            reflex.start();
        }
        // PC Latency Stats' ping, which came before the input that the frame
        // reads next, which most often came during Reflex's sleep: the frame
        // marks it, as the one that reads the input that came with it. Not
        // with the other pacers, which mark nothing.
        if window.take_ping()
            && let Some(reflex) = &mut reflex_frame
        {
            reflex.pinged();
        }
        if let Some(pacer) = pacer.as_mut().filter(|_| kgames) {
            let now = clock::now();
            if pacer.start(now)
                && let Some(performance) = &mut ui.performance
            {
                performance.late_frame(now);
            }
        }

        // The input, read as late as it can be, all of it in the cursor's
        // mode that the last frame left the window in. The frame draws the
        // pointer exactly while Windows' cursor is kept, as this pass's check
        // left it, and as the reader read the mice by, which a script's
        // frames, and those without input, never do, and hidden, in
        // GameInput's cursor mode as the frame leaves it, as Windows draws its
        // own cursor in Windows'. The frame's Ctrl+Shift+Alt+F11 or cursor
        // button switches the mode that it leaves.
        let input = source.read(&mut window, &ui, &mut program)?;
        ui.keeps_cursor = window.keeps_cursor();
        let (width, height) = presenter.size();
        let size = Size::new(width as f32, height as f32);
        if problems.is_empty() {
            ui.frame(&mut program, &input.frame, Vec::new(), size);
        } else {
            // The error instead of the program, until the setup is right.
            ui.frame_of(&unsupported_setup(&problems), &input.frame, size);
        }
        // Where Windows' cursor shows as it's let go of, or as the frame's
        // Ctrl+Shift+Alt+F11 or cursor button switches to Windows' cursor
        // mode, which the window takes on in the frame that it's pressed in,
        // before it's presented, and which the next frame's input is read
        // in.
        if let Some(at) = ui.pointer() {
            window.set_pointer(at);
        }
        window.set_cursor_mode(ui.cursor_mode());
        // The frame's Ctrl+Shift+Alt+F9 switches the frame pacer, from the
        // next frame on. What KGames' knew of the frames before is stale once
        // it's switched on again, as the loop didn't wait for the screen
        // without it, so it starts again, with the next frame at once.
        if ui.frame_pacer() != frame_pacer
            && let Some(pacer) = &mut pacer
        {
            pacer.restart();
        }
        let mut closed = false;
        for request in std::mem::take(&mut ui.requests) {
            match request {
                Request::Close => closed = true,
            }
        }
        // Ctrl+Shift+Alt+F12 quits, once the frame has had the input that
        // came before it, and so does a program that closes itself, except
        // in a scripted run, whose frame that closes is drawn and checked
        // first.
        if input.quit || (closed && input.script.is_none()) {
            return finish(&mut gpu, source);
        }
        if program.title() != title {
            title = program.title();
            window.set_title(&title);
        }

        let capture = input.script.as_ref().is_some_and(|script| !script.captures.is_empty());
        if let Some(reflex) = &mut reflex_frame {
            reflex.simulated();
        }
        let mark = |step| {
            if let Some(reflex) = &mut reflex_frame {
                reflex.presenting(step);
            }
        };
        let image = draw(&mut gpu, &mut presenter, &mut renderer, &mut ui, &mut program, problems.is_empty(), capture, mark)?;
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

// Stops Reflex's frame pacer for the rest of the run once NVIDIA's driver
// failed it, and says why, in a notice and in the PerfBar, as `no Reflex`.
// The driver's sleep mode goes off first if it can, so that it holds frames
// as it does without Reflex.
fn stop_reflex_on_failure(reflex: &mut Option<ReflexPacer>, ui: &mut Interface) {
    let Some(error) = reflex.as_mut().and_then(ReflexPacer::take_failure) else {
        return;
    };
    if let Some(mut stopped) = reflex.take() {
        stopped.set_rate(None);
    }
    ui.environment.reflex = false;
    ui.notices.push(reflex_notice(&format!("It stopped, so its frame pacer paces nothing. {error}")));
}

fn reflex_notice(message: &str) -> Notice {
    Notice {
        title: "NVIDIA Reflex".to_string(),
        message: message.to_string(),
    }
}

// The display's current refresh rate for `monitor`, if known.
fn monitor_refresh_rate(monitor: HMONITOR) -> Option<f64> {
    let displays = displays::enumerate().ok()?;
    displays.iter().find(|display| display.monitor == monitor).and_then(|display| display.refresh_rate)
}

// The display to open on: --display's, which must be connected, or else the
// setting's, or else the primary one, with a notice that the setting's
// display isn't connected.
fn choose_display<'a>(displays: &'a [Display], arguments: &Arguments, startup: &mut Startup) -> Result<&'a Display, String> {
    let primary = displays::primary(displays).ok_or("There's no primary display.")?;
    let setting = startup.common.display.clone();
    match &arguments.display {
        Some(name) if name.eq_ignore_ascii_case("Primary") => Ok(primary),
        Some(name) => displays::find(displays, name).ok_or_else(|| {
            let connected: Vec<&str> = displays.iter().map(|display| display.identifier.as_str()).collect();
            format!("The display {name} isn't connected. These are: {}.", connected.join(", "))
        }),
        None if setting.eq_ignore_ascii_case("Primary") => Ok(primary),
        None => Ok(displays::find(displays, &setting).unwrap_or_else(|| {
            let message = format!("The display {setting} isn't connected, so the window is on the primary display.");
            startup.notify("Settings.json", &message);
            primary
        })),
    }
}

// Draws a frame: white, the program's 3D, unless it's hidden, and the
// interface over them, and presents it, saying to `mark` where it is as it
// presents. Returns what the frame shows, if it's captured.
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

// Waits for the GPU to finish the last frame, as the presenter does as it
// goes, on every way out of the loop, but says so when the wait fails, and
// says whether a script's expectations were met.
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

// Where the frames' input comes from: the user's devices, read with
// GameInput, or a script, on a clock of its own, which the user's input
// never reaches.
enum Source {
    User {
        // None with --no-input.
        devices: Option<Rc<RefCell<Devices>>>,
        reader: Box<InputReader>,
        // When the last frame read its input, which the next one's delta is
        // from: none before the first, whose delta is 0.
        last: Option<Instant>,
    },
    Script {
        runner: ScriptRunner,
        // The next frame's number, from 0.
        frame: u64,
        // Where captures go.
        folder: PathBuf,
    },
}

// A frame's input, from its source, and what the platform does with the
// rest of what it read.
struct Input {
    frame: FrameInput,
    // Whether Ctrl+Shift+Alt+F12 was pressed, which quits.
    quit: bool,
    // When GameInput got each reading that the frame took, for the input
    // latency.
    input_times: Vec<i64>,
    // What a script does around the frame.
    script: Option<ScriptFrame>,
}

impl Source {
    // Every program needs GameInput 4.1.324 installed, and doesn't start
    // without it, even when it doesn't read it (see Library/game-input).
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

    // The devices, for programs that read them themselves.
    fn devices(&self) -> Option<Rc<RefCell<Devices>>> {
        match self {
            Source::User { devices, .. } => devices.clone(),
            Source::Script { .. } => None,
        }
    }

    // The frame's input. A script's steps for the program happen here, before
    // the frame.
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

    // After a scripted frame is drawn: saves its captures, with the state,
    // and checks its expectations, even if the program closed itself in it.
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
