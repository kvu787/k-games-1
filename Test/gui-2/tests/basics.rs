// Tests the library's parts that need no window: geometry, colors, keys, how
// a frame's events come in steps and fold into each step's input, settings,
// the command line, and text in the pixel font.

use gui_2::json::{self, Value};
use gui_2::tokens::{CHARACTER_SPACING, LINE_SPACING};
use gui_2::{Arguments, Color, CommonSettings, CursorMode, Event, Fonts, Input, Key, Modifiers, MouseButton, Point, Rect, Settings, Shortcut, Size, Startup};

// A rectangle counts its left and top edges but not its right and bottom
// ones, and an inset or a part outside it leaves it empty.
#[test]
fn rectangles_hold_points_and_overlap() {
    assert!(Rect::new(0.0, 0.0, 10.0, 10.0).contains(Point::new(0.0, 9.9)));
    assert!(!Rect::new(0.0, 0.0, 10.0, 10.0).contains(Point::new(10.0, 5.0)));
    assert_eq!(Rect::new(0.0, 0.0, 10.0, 10.0).intersect(Rect::new(20.0, 0.0, 5.0, 5.0)).width, 0.0);
    assert_eq!(Rect::new(0.0, 0.0, 100.0, 40.0).inset(3.0), Rect::new(3.0, 3.0, 94.0, 34.0));
    assert_eq!(Rect::new(10.0, 10.0, 100.0, 20.0).at_fraction(Point::new(0.25, 0.5)), Point::new(35.0, 20.0));
}

#[test]
fn colors_go_to_linear_light_and_back() {
    let [r, g, b] = Color::from_linear(0.5, 0.0, 1.0).to_linear();
    assert!((r - 0.5).abs() < 0.01 && g == 0.0 && (b - 1.0).abs() < 1e-6);
    assert_eq!(Color::from_bytes([28, 218, 97, 255]).to_bytes(), [28, 218, 97, 255]);
}

#[test]
fn keys_have_names_that_parse_back() {
    for key in [Key::A, Key::F12, Key::LEFT, Key::SPACE, Key::ENTER, Key::ESCAPE, Key(b'7'), Key::PAGE_DOWN, Key::DELETE] {
        assert_eq!(Key::parse(&key.name()), Some(key), "{}", key.name());
    }
    assert_eq!(Key::parse("f12"), Some(Key::F12));
    assert_eq!(Key::parse("Nope"), None);
    assert_eq!(Shortcut::parse("Ctrl+S"), Some(Shortcut::new(Modifiers::CONTROL, Key::S)));
    assert_eq!(Shortcut::parse("Ctrl+Shift+Z"), Some(Shortcut::new(Modifiers::CONTROL_SHIFT, Key::Z)));
    assert_eq!(Shortcut::parse("Hyper+S"), None);
    assert_eq!(Shortcut::new(Modifiers::CONTROL_SHIFT, Key::S).name(), "Ctrl+Shift+S");
}

#[test]
fn events_fold_into_a_frame_of_input() {
    let mut input = Input::default();
    input.resize(Size::new(100.0, 100.0));
    input.begin(0.0, &[Event::MouseMoved { x: 5.0, y: 5.0 }, Event::ButtonPressed(MouseButton::Left)]);
    assert!(input.button_pressed(MouseButton::Left) && input.button_down(MouseButton::Left));
    input.begin(0.1, &[Event::ButtonReleased(MouseButton::Left)]);
    assert!(input.button_released(MouseButton::Left) && !input.button_down(MouseButton::Left));
    input.begin(0.2, &[Event::ButtonPressed(MouseButton::Left)]);
    // A release of what isn't held, which the reader never gives, changes
    // nothing.
    input.begin(0.3, &[Event::ButtonReleased(MouseButton::Left), Event::KeyReleased(Key::ALT)]);
    assert!(input.button_released(MouseButton::Left) && !input.key_released(Key::ALT));
    input.begin(0.4, &[Event::ButtonReleased(MouseButton::Left)]);
    assert!(!input.button_released(MouseButton::Left));
    input.begin(0.5, &[Event::KeyPressed(Key::ALT)]);
    assert!(input.key_down(Key::ALT));
    input.begin(0.6, &[Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::S)]);
    assert!(input.shortcut_pressed(Shortcut::new(Modifiers::new(true, false, true), Key::S)));
}

// A frame's events come in steps, which the interface handles one at a time,
// each on the state the steps before it left. A step ends with an event that
// does something, and the moves before it are its own. Moves of the pointer after the frame's last such event are a step of their own,
// and moves of only the gamepad's sticks are the last step's.
#[test]
fn a_frame_s_events_come_in_steps_that_each_end_with_one_that_does_something() {
    use gui_2::{Gamepad, GamepadButtons};
    let stick = Gamepad {
        connected: true,
        left_stick: Point::new(0.5, 0.0),
        ..Gamepad::default()
    };
    let holding_a = Gamepad {
        buttons: GamepadButtons(GamepadButtons::A),
        ..stick
    };
    let pressed = |key: Key| Event::KeyPressed(key);
    let mut input = Input::default();
    let events = [
        Event::MouseMoved { x: 1.0, y: 1.0 },
        Event::ButtonPressed(MouseButton::Left),
        pressed(Key::A),
        Event::Gamepad(stick),
        Event::KeyReleased(Key::A),
        Event::MouseMoved { x: 2.0, y: 2.0 },
    ];
    let steps = input.steps(&events);
    assert_eq!(steps, [&events[0..2], &events[2..3], &events[3..5], &events[5..6]]);
    let events = [Event::ButtonReleased(MouseButton::Left), Event::Gamepad(stick)];
    assert_eq!(input.steps(&events), [&events[..]]);
    // A change of the gamepad's buttons does something, and a move of its
    // sticks while they're held doesn't.
    let moved = Gamepad {
        left_stick: Point::new(0.9, 0.0),
        ..holding_a
    };
    let events = [Event::Gamepad(holding_a), Event::Gamepad(moved), Event::Gamepad(stick)];
    assert_eq!(input.steps(&events), [&events[0..1], &events[1..3]]);
    // A frame without events is one step.
    assert_eq!(input.steps(&[]), [&[] as &[Event]]);
}

#[test]
fn settings_keep_their_defaults_when_missing_or_wrong() {
    let mut settings = Settings::from_text(r#"{ "Volume": 3, "Mode": "fast", "Name": 5 }"#);
    let volume = settings.value("Volume", 1.0.into(), |value| match value {
        Value::Number(volume) if *volume <= 2.0 => Ok(*volume),
        _ => Err("must be at most 2".to_string()),
    });
    assert_eq!(volume, 1.0);
    assert_eq!(settings.choice_of("Mode", "Slow", &["Slow", "Fast"], |name| name), "Fast");
    assert_eq!(settings.string("Name", "Ada"), "Ada");
    assert!(settings.boolean("Missing", true));
    assert_eq!(settings.problems(), ["Volume must be at most 2, so it's the default.", "Name must be text, not 5, so it's the default."]);
    let broken = Settings::from_text("{ \"A\": ");
    assert_eq!(broken.problems().len(), 1);
}

#[test]
fn a_missing_settings_file_is_written_with_the_defaults() {
    let folder = std::env::temp_dir().join(format!("Gui2Tests{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Settings.json");
    let _ = std::fs::remove_file(&path);
    let mut settings = Settings::load(&path);
    settings.boolean("Muted", true);
    settings.value("DeadZone", 0.1.into(), |_| Ok(()));
    settings.write_if_missing().unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    assert!(written.contains("\"Muted\": true") && written.contains("\"DeadZone\": 0.1"), "{written}");
    std::fs::remove_dir_all(&folder).unwrap();
}

// Only a file that isn't there is missing. One that can't be read, like one
// saved as UTF-16, or with a byte that isn't UTF-8, is kept as it is, and
// every setting has its default, which a notice tells of.
#[test]
fn a_settings_file_that_can_t_be_read_is_kept() {
    let folder = std::env::temp_dir().join(format!("Gui2UnreadableSettings{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Settings.json");
    let utf16: Vec<u8> = [0xFEFF_u16].into_iter().chain("{ \"Display\": \"CVVNY2\" }".encode_utf16()).flat_map(u16::to_le_bytes).collect();
    for bytes in [utf16, b"{ \"Display\": \"Caf\xE9\" }".to_vec()] {
        std::fs::write(&path, &bytes).unwrap();
        let mut startup = Startup::new(Settings::load(&path), &folder, false);
        assert_eq!(startup.common, CommonSettings::read(&mut Settings::from_text("{}")));
        startup.settings.boolean("Own", false);
        startup.settings.write_if_missing().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let problems = startup.settings.problems();
        assert!(problems.len() == 1 && problems[0].starts_with("Couldn't read it: ") && problems[0].ends_with(". Every setting has its default."), "{problems:?}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_settings_every_program_has_start_its_display_and_cursor() {
    let read = |text: &str| {
        let mut settings = Settings::from_text(text);
        (CommonSettings::read(&mut settings), settings.problems().to_vec())
    };
    let (defaults, problems) = read("{}");
    let expected = CommonSettings {
        display: "Primary".to_string(),
        cursor: CursorMode::GameInput,
        reflex_boost: gui_2::REFLEX_BOOST,
    };
    assert_eq!((defaults, problems.len()), (expected, 0));
    // Words ignore case.
    let (other, problems) = read(r#"{ "Display": "CVVNY2", "Cursor": "windows", "ReflexBoost": false }"#);
    assert_eq!(
        other,
        CommonSettings {
            display: "CVVNY2".to_string(),
            cursor: CursorMode::Windows,
            reflex_boost: false,
        }
    );
    assert!(problems.is_empty(), "{problems:?}");
    // A wrong cursor is the default, and a notice says why.
    assert_eq!(read(r#"{ "Cursor": "GameInput" }"#).0.cursor, CursorMode::GameInput);
    let (wrong, problems) = read(r#"{ "Cursor": "Hardware" }"#);
    assert_eq!(wrong.cursor, CursorMode::GameInput);
    assert_eq!(problems, ["Cursor must be \"GameInput\" or \"Windows\", not \"Hardware\", so it's the default."]);
    let (wrong, problems) = read(r#"{ "Cursor": true }"#);
    assert_eq!(wrong.cursor, CursorMode::GameInput);
    assert_eq!(problems, ["Cursor must be \"GameInput\" or \"Windows\", not true, so it's the default."]);
    // So is a wrong boost.
    assert!(read(r#"{ "ReflexBoost": true }"#).0.reflex_boost);
    let (wrong, problems) = read(r#"{ "ReflexBoost": "off" }"#);
    assert_eq!(wrong.reflex_boost, gui_2::REFLEX_BOOST);
    assert_eq!(problems, ["ReflexBoost must be true or false, not \"off\", so it's the default."]);
}

#[test]
fn a_missing_settings_file_is_written_with_the_settings_every_program_has() {
    let folder = std::env::temp_dir().join(format!("Gui2CommonSettings{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Settings.json");
    let _ = std::fs::remove_file(&path);
    // A program's start reads them, as `run` does, before the program's own.
    let mut startup = Startup::new(Settings::load(&path), &folder, false);
    startup.settings.boolean("Own", false);
    startup.settings.write_if_missing().unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    let expected = format!("{{\n  \"Display\": \"Primary\",\n  \"Cursor\": \"GameInput\",\n  \"ReflexBoost\": {},\n  \"Own\": false\n}}\n", gui_2::REFLEX_BOOST);
    assert_eq!(written, expected);
    std::fs::remove_dir_all(&folder).unwrap();
}

// Every program's Settings.json lists the settings that every program has,
// each valid, so that each can be seen and changed there.
#[test]
fn every_programs_settings_file_has_the_settings_every_program_has() {
    let programs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Program");
    let mut files = 0;
    for entry in std::fs::read_dir(&programs).unwrap() {
        let folder = entry.unwrap().path();
        // Only gui-2's programs: Test/gui-1 checks gui-1's.
        let manifest = std::fs::read_to_string(folder.join("Cargo.toml")).unwrap_or_default();
        if !manifest.lines().any(|line| line.starts_with("gui-2 = ")) {
            continue;
        }
        let path = folder.join("Settings.json");
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        files += 1;
        let Ok(Value::Object(members)) = json::parse(&text) else {
            panic!("{} isn't a JSON object", path.display());
        };
        let mut settings = Settings::from_text(&text);
        CommonSettings::read(&mut settings);
        assert!(settings.problems().is_empty(), "{}: {:?}", path.display(), settings.problems());
        for name in ["Display", "Cursor", "ReflexBoost"] {
            assert!(members.iter().any(|(member, _)| member == name), "{} doesn't have {name}", path.display());
        }
    }
    assert!(files >= 1, "found no gui-2 program's Settings.json in {}", programs.display());
}

// Programs have no vertical sync of their own, so the command line has no
// say in it: --vsync and --no-vsync are unknown arguments. --reflex-boost
// starts a run with Reflex's boost on or off, instead of as the ReflexBoost
// setting says.
#[test]
fn the_command_line_says_what_it_takes() {
    let parse = |arguments: &[&str]| Arguments::parse(arguments.iter().map(|argument| argument.to_string()), &[]);
    let every = "Every program takes --display <identifier>, --no-activate, --no-input, --reflex-boost <on or off>, and --script <path> with --output <folder>.";
    assert_eq!(parse(&[]).unwrap().reflex_boost, None);
    assert_eq!(parse(&["--reflex-boost", "on"]).unwrap().reflex_boost, Some(true));
    assert_eq!(parse(&["--reflex-boost", "OFF"]).unwrap().reflex_boost, Some(false));
    assert_eq!(parse(&["--reflex-boost", "on", "--reflex-boost", "off"]).unwrap().reflex_boost, Some(false));
    assert_eq!(parse(&["--reflex-boost", "maybe"]).unwrap_err(), "--reflex-boost takes on or off, not maybe.");
    assert_eq!(parse(&["--reflex-boost"]).unwrap_err(), "--reflex-boost needs a value after it.");
    for argument in ["--nope", "--vsync", "--no-vsync"] {
        assert_eq!(parse(&[argument]).unwrap_err(), format!("Unknown argument {argument}. {every}"));
    }
    assert_eq!(parse(&["--display"]).unwrap_err(), "--display needs a value after it.");
    let parsed = parse(&["--display", "CVVNY2", "--no-activate", "--no-input"]).unwrap();
    assert_eq!(parsed.display.as_deref(), Some("CVVNY2"));
    assert!(parsed.no_activate && parsed.no_input);
}

// Text is the pixel font at its own size, a pixel between characters and 2
// between lines: measuring is counting, whatever the glyphs are.
#[test]
fn text_is_measured_in_the_pixel_font() {
    let fonts = Fonts::new().unwrap();
    let font = fonts.font();
    let (width, height) = (font.glyph_width as f32, font.glyph_height as f32);
    assert_eq!((CHARACTER_SPACING, LINE_SPACING), (1, 2.0));
    assert_eq!(fonts.advance(), width + CHARACTER_SPACING as f32);
    assert_eq!(fonts.measure(""), Size::new(0.0, height));
    assert_eq!(fonts.measure("H"), Size::new(width, height));
    assert_eq!(fonts.measure("Hello"), Size::new(5.0 * width + 4.0 * CHARACTER_SPACING as f32, height));
    // Every character is as wide, and one that isn't ASCII is one.
    assert_eq!(fonts.measure("iiiii"), fonts.measure("WWWWW"));
    assert_eq!(fonts.measure("é"), fonts.measure("?"));
    assert_eq!(fonts.line_height(), height + LINE_SPACING);
    assert_eq!(fonts.measure_lines(["one", "three", "two"]), Size::new(fonts.measure("three").width, 3.0 * height + 2.0 * LINE_SPACING));
}

// The README's example program, which must keep working as it says.
mod readme {
    use gui_2::{Context, CursorMode, Headless, InfoCard, Key, Modifiers, Program, Tree, Ui};

    #[derive(Clone)]
    enum Message {
        Count,
    }

    struct Counter {
        count: u32,
    }

    impl Program for Counter {
        type Message = Message;

        fn title(&self) -> String {
            "Counter".to_string()
        }

        // Space counts.
        fn input(&self, ui: &Ui) -> Vec<Message> {
            if ui.key_pressed(Key::SPACE) { vec![Message::Count] } else { Vec::new() }
        }

        fn update(&mut self, message: Message, _ui: &mut Context<Message>) {
            match message {
                Message::Count => self.count += 1,
            }
        }

        fn view(&self, ui: &Ui) -> Tree {
            let mut tree = Tree::new();
            let count = self.count.to_string();
            let card = InfoCard {
                title: "Counter",
                description: "Counts the presses of Space",
                rows: &[("Presses", &count)],
                keys: &[("Space", "Count")],
            };
            tree.info_card(ui, &card);
            tree
        }
    }

    #[test]
    fn the_readme_s_example_works_as_it_says() {
        let mut app = Headless::new(Counter { count: 0 });
        app.key(Key::SPACE).key(Key::SPACE);
        assert_eq!(app.program.count, 2);
        assert_eq!(app.label(InfoCard::NAME).as_deref(), Some("Counter"));
        app.key_with(Modifiers::CONTROL_SHIFT_ALT, Key::F11);
        assert_eq!(app.ui.cursor_mode(), CursorMode::Windows);
    }
}
