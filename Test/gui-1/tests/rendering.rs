// Draws frames offscreen with the GPU, without a window, and checks their
// pixels: the theme's background, a card, an accent button's fill and label,
// a standard button's elevation border, that widgets draw a new state whole
// on the frame that makes it, that a press draws all it did on its own frame,
// that a selection that moves leaves its old item on that frame, that a
// release shows on its own frame, that a context menu's items look like a
// menu's, that a popup is drawn past the edge of the scroll area that its
// widget is in, WinUI's glyphs for chevrons, whether the
// PerfBar says that vertical sync is on, the PerfBar's colors in each theme,
// the page for an unsupported setup, and the pointer that a window draws
// while it has focus. Frames are drawn in the screen's pixels, SCALE of them
// in each logical pixel, which logical_pixel and screen_pixels find under
// the layout's.

use gui_1::controls::MENU_BAR_HEIGHT;
use gui_1::graphics::{AdapterChoice, Gpu, Image, write_png};
use gui_1::tokens::{PERF_BAR_HEIGHT, SCALE, WINDOW_WIDTH};
use gui_1::{
    Button, Canvas, Card, CheckBox, Color, ComboBox, Context, Cursor, Event, Headless, Icon, Interface, Key, ListView, MenuBar, MenuItem, Modifiers, MouseButton, Palette,
    Point, Program, RadioGroup, Rect, ScrollArea, Segmented, SelectorBar, Sense, Slider, Text, Theme, ThemeKind, ToggleSwitch, Tree, Ui, View, Widget, logical_pixel, screen_pixels,
    unsupported_setup,
};

// The PerfBar's height in the screen's pixels, whose stats change from frame
// to frame.
const PERF_BAR_ROWS: u32 = (PERF_BAR_HEIGHT * SCALE) as u32;

struct Page;

impl Program for Page {
    type Message = ();

    fn title(&self) -> String {
        "Page".to_string()
    }

    fn update(&mut self, _message: (), _ui: &mut Context<()>) {}

    fn view(&self, ui: &mut Ui) -> Tree<()> {
        let mut tree = Tree::new();
        tree.card(ui, None, Rect::new(40.0, 40.0, 400.0, 200.0), Card::new("A card"), |_, card, area| {
            let [accent, standard] = area.content.top_strip(32.0).columns::<2>(8.0);
            card.add("Accent", accent, Button::new("Accent").accent());
            card.add("Standard", standard, Button::new("Standard"));
        });
        tree
    }
}

fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).take(3).all(|(a, b)| (*a as i32 - b as i32).abs() <= 2)
}

fn save(image: &Image, name: &str) {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/TestOutput");
    std::fs::create_dir_all(&folder).unwrap();
    write_png(&folder.join(format!("{name}.png")), image).unwrap();
}

#[test]
fn a_frame_draws_the_background_the_widgets_and_their_text() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    for kind in [ThemeKind::Light, ThemeKind::Dark] {
        let mut app = Headless::with_theme(Page, kind);
        let image = app.render(&mut gpu).unwrap();
        let theme = Theme::new(kind);
        save(&image, &format!("Page{}", kind.name()));
        assert_eq!((image.width, image.height), (3840, 2160));
        let pixel = |x: u32, y: u32| logical_pixel(&image, x, y);
        assert!(close(pixel(1000, 1000), theme.background.to_bytes()), "{:?}", pixel(1000, 1000));
        // The card is its fill over the background.
        assert!(close(pixel(400, 220), theme.card_opaque().to_bytes()), "{:?}", pixel(400, 220));
        // The accent button's fill, between its label and its edge.
        let button = app.target("Accent");
        let fill = pixel(button.x as u32 + 6, button.center().y as u32);
        assert!(close(fill, theme.accent.over(theme.card_opaque()).to_bytes()), "{fill:?}");
        // Its label is in text_on_accent: some pixel in its middle is.
        let middle = Rect::new(button.x + 40.0, button.y + 8.0, button.width - 80.0, button.height - 16.0);
        let found = screen_pixels(middle).any(|(x, y)| close(image.pixel(x, y), theme.text_on_accent.to_bytes()));
        assert!(found, "the button's label didn't draw");
        // A standard button's elevation border is darker on one edge than
        // the other: the bottom in the light theme, the top in the dark one.
        let standard = app.target("Standard");
        let x = standard.center().x as u32 + 40;
        let top = pixel(x, standard.y as u32);
        let bottom = pixel(x, standard.bottom() as u32 - 1);
        let (stronger, weaker) = match kind {
            ThemeKind::Light => (bottom, top),
            ThemeKind::Dark => (top, bottom),
        };
        let brightness = |pixel: [u8; 4]| pixel[0] as i32 + pixel[1] as i32 + pixel[2] as i32;
        match kind {
            ThemeKind::Light => assert!(brightness(stronger) < brightness(weaker), "{top:?} {bottom:?}"),
            ThemeKind::Dark => assert!(brightness(stronger) > brightness(weaker), "{top:?} {bottom:?}"),
        }
    }
}

// A widget of each kind whose look follows the input, and a menu bar with a
// submenu.
#[derive(Default)]
struct States {
    on: bool,
    checked: bool,
    size: usize,
    level: f64,
    alignment: usize,
    tab: usize,
    pick: usize,
    row: Option<usize>,
    color: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    On(bool),
    Checked(bool),
    Size(usize),
    Level(f64),
    Alignment(usize),
    Tab(usize),
    Pick(usize),
    Row(usize),
    Color(usize),
}

const SIZES: [&str; 3] = ["Small", "Medium", "Large"];
const COLORS: [Color; 4] = [Color::hex(0xD13438), Color::hex(0x107C10), Color::hex(0x0078D4), Color::hex(0x8764B8)];

fn menus() -> Vec<(&'static str, Vec<MenuItem<Msg>>)> {
    let recent = vec![MenuItem::new("First"), MenuItem::new("Second")];
    vec![("File", vec![MenuItem::new("Open"), MenuItem::submenu("Recent", recent)])]
}

impl Program for States {
    type Message = Msg;

    fn title(&self) -> String {
        "States".to_string()
    }

    fn update(&mut self, message: Msg, _ui: &mut Context<Msg>) {
        match message {
            Msg::On(on) => self.on = on,
            Msg::Checked(checked) => self.checked = checked,
            Msg::Size(size) => self.size = size,
            Msg::Level(level) => self.level = level,
            Msg::Alignment(alignment) => self.alignment = alignment,
            Msg::Tab(tab) => self.tab = tab,
            Msg::Pick(pick) => self.pick = pick,
            Msg::Row(row) => self.row = Some(row),
            Msg::Color(color) => self.color = Some(color),
        }
    }

    fn view(&self, ui: &mut Ui) -> Tree<Msg> {
        let mut tree = Tree::new();
        let top = ui.content_top();
        tree.add("Menus", Rect::new(40.0, top + 8.0, 200.0, MENU_BAR_HEIGHT), MenuBar::new(menus()));
        tree.card(ui, None, Rect::new(40.0, top + 300.0, 480.0, 800.0), Card::new("States"), |ui, card, area| {
            let mut area = area.content;
            card.add("Button", area.cut_top(32.0, 8.0), Button::new("Button"));
            card.add("Switch", area.cut_top(32.0, 8.0), ToggleSwitch::new(self.on, "Switch").on_change(Msg::On));
            card.add("Check", area.cut_top(32.0, 8.0), CheckBox::new(self.checked, "Check").on_change(Msg::Checked));
            card.add("Size", area.cut_top(RadioGroup::<Msg>::height(SIZES.len()), 8.0), RadioGroup::new(self.size, &SIZES).on_select(Msg::Size));
            card.add("Level", area.cut_top(32.0, 8.0), Slider::new(self.level, 0.0, 1.0).on_change(Msg::Level));
            card.add("Alignment", area.cut_top(32.0, 8.0), Segmented::new(self.alignment, &["Left", "Center", "Right"]).on_select(Msg::Alignment));
            card.add("Tabs", area.cut_top(48.0, 8.0), SelectorBar::new(self.tab, &["First", "Second", "Third"]).on_select(Msg::Tab));
            card.add("Pick", area.cut_top(32.0, 8.0), ComboBox::new(self.pick, &["One", "Two", "Three"]).on_select(Msg::Pick));
            // As tall as its rows, so that it has no scroll bar, whose thumb
            // waits for the pointer to rest on it before it widens.
            let rows = area.cut_top(120.0, 8.0);
            let list = ListView::new(3, 40.0).selection(self.row).on_select(Msg::Row);
            let shown = list.rows(ui, "Rows", rows);
            card.container(Some("Rows"), rows, list, |list| {
                for index in shown.indices() {
                    list.draw(shown.content(index), Text::label(format!("Row {index}")));
                }
            });
            card.add("Colors", area.cut_top(32.0, 8.0), Palette::new(self.color, &COLORS).on_pick(Msg::Color));
        });
        tree
    }
}

#[test]
fn widgets_draw_a_new_state_whole_on_the_frame_that_makes_it() {
    // Each step is input that changes how a widget looks, and after which
    // nothing changes. The frame that reads the input is drawn, and then
    // the frame a second later, which must be the same below the PerfBar,
    // whose numbers do change. A widget that eased, faded or slid to its
    // new state, even over WinUI's fastest 83 ms, would be less than half
    // way there in the first.
    type Step = fn(&mut Headless<States>);
    let steps: [(&str, Step); 19] = [
        ("the pointer onto a button", |app| {
            app.move_to("Button");
        }),
        ("a press of the button", |app| {
            app.press("Button");
        }),
        ("its release", |app| {
            app.release();
        }),
        ("a press of a toggle switch, which turns it on", |app| {
            app.press("Switch");
        }),
        ("its release", |app| {
            app.release();
        }),
        ("a click of a checkbox", |app| {
            app.click("Check");
        }),
        ("a click of a radio button", |app| {
            app.click("Size/Large");
        }),
        ("a press of a slider", |app| {
            app.press("Level");
        }),
        ("its release", |app| {
            app.release();
        }),
        ("a click of a segment", |app| {
            app.click("Alignment/Right");
        }),
        ("a click of a tab", |app| {
            app.click("Tabs/Third");
        }),
        ("a click of a list's row", |app| {
            app.click("Rows/2");
        }),
        ("a combo box's list opening", |app| {
            app.click("Pick");
        }),
        ("the pointer onto its item", |app| {
            app.move_to("Pick/1");
        }),
        ("choosing the combo box's item", |app| {
            app.click("Pick/1");
        }),
        ("a menu opening", |app| {
            app.click("Menus/File");
        }),
        ("its submenu opening", |app| {
            app.move_to("Menus/File/Menu/Recent");
        }),
        ("the pointer onto the submenu's item", |app| {
            app.move_to("Menus/File/Menu/Recent/Menu/First");
        }),
        ("choosing the submenu's item", |app| {
            app.click("Menus/File/Menu/Recent/Menu/First");
        }),
    ];
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = Headless::new(States::default());
    app.frame();
    for (index, (step, act)) in steps.into_iter().enumerate() {
        act(&mut app);
        let now = app.render(&mut gpu).unwrap();
        app.wait(1.0);
        let later = app.render(&mut gpu).unwrap();
        let below = (PERF_BAR_ROWS * now.width * 4) as usize;
        if now.pixels[below..] == later.pixels[below..] {
            continue;
        }
        save(&now, &format!("States{index}Now"));
        save(&later, &format!("States{index}Later"));
        let (x, y) = (PERF_BAR_ROWS..now.height)
            .flat_map(|y| (0..now.width).map(move |x| (x, y)))
            .find(|&(x, y)| now.pixel(x, y) != later.pixel(x, y))
            .unwrap();
        panic!("after {step}, ({x}, {y}) was {:?} and a second later {:?}", now.pixel(x, y), later.pixel(x, y));
    }
    // The steps did what they say.
    let program = &app.program;
    assert!(program.on && program.checked);
    assert_eq!((program.size, program.alignment, program.tab, program.pick, program.row), (2, 2, 2, 1, Some(2)));
}

#[test]
fn a_press_draws_all_it_did_on_its_own_frame() {
    // A press acts as the button goes down: the frame that reads it draws
    // the switch on, the box checked, the item selected or the menu open,
    // and is the same a second later, with the button still held.
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = Headless::new(States::default());
    app.frame();
    for name in ["Switch", "Check", "Size/Medium", "Alignment/Center", "Tabs/Second", "Rows/1", "Colors/1", "Menus/File"] {
        app.press(name);
        let now = app.render(&mut gpu).unwrap();
        app.wait(1.0);
        let later = app.render(&mut gpu).unwrap();
        let below = (PERF_BAR_ROWS * now.width * 4) as usize;
        if now.pixels[below..] != later.pixels[below..] {
            save(&now, "PressNow");
            save(&later, "PressLater");
            panic!("the press of {name} didn't draw all it did on its own frame");
        }
        app.release();
    }
    let program = &app.program;
    assert!(program.on && program.checked);
    assert_eq!((program.size, program.alignment, program.tab, program.row, program.color), (1, 1, 1, Some(1), Some(1)));
    assert_eq!(app.ui.popup_name(), Some("Menus/File/Menu"));
}

#[test]
fn a_selection_leaves_its_old_item_on_the_frame_that_moves_it() {
    // A press selects a list's row, a radio button, a segment, a tab or a
    // swatch. The frame that reads the input applies its message and then
    // describes every item from the model, so even when the selection moves
    // to an item after the old one, that very frame draws the old item
    // without it, the same as a second later.
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = Headless::new(States::default());
    app.frame();
    let moves = [("Rows/0", "Rows/2"), ("Size/Small", "Size/Large"), ("Alignment/Left", "Alignment/Right"), ("Tabs/First", "Tabs/Third"), ("Colors/0", "Colors/2")];
    for (old, new) in moves {
        app.click(old).press(new);
        let now = app.render(&mut gpu).unwrap();
        app.wait(1.0);
        let later = app.render(&mut gpu).unwrap();
        app.release();
        if let Some((x, y)) = first_difference(&now, &later, app.target(old)) {
            save(&now, "SelectionNow");
            save(&later, "SelectionLater");
            panic!("{old} still looked selected on the frame that selected {new}, at ({x}, {y})");
        }
    }
    let program = &app.program;
    assert_eq!((program.row, program.size, program.alignment, program.tab, program.color), (Some(2), 2, 2, 2, Some(2)));
}

#[test]
fn a_release_shows_on_the_frame_that_reads_it() {
    // A widget that the left button holds down looks pressed until the
    // frame that reads the release, which draws it as it looks from then
    // on, with what its press did, like a switch that's flipped or a menu
    // that's open, and not pressed for a frame more.
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = Headless::new(States::default());
    app.frame();
    for name in ["Button", "Switch", "Check", "Size/Medium", "Level", "Alignment/Center", "Tabs/Second", "Rows/1", "Colors/1", "Menus/File"] {
        app.press(name).queue(&[Event::ButtonReleased(MouseButton::Left)]).frame();
        let now = app.render(&mut gpu).unwrap();
        app.wait(1.0);
        let later = app.render(&mut gpu).unwrap();
        if let Some((x, y)) = first_difference(&now, &later, app.target(name)) {
            save(&now, "ReleaseNow");
            save(&later, "ReleaseLater");
            panic!("{name} didn't look let go on the frame that let go of it, at ({x}, {y})");
        }
    }
    let program = &app.program;
    assert!(program.on && program.checked);
    assert_eq!((program.size, program.alignment, program.tab, program.row, program.color), (1, 1, 1, Some(1), Some(1)));
    assert_eq!(app.ui.popup_name(), Some("Menus/File/Menu"));
}

// The first of the screen's pixels in the logical area that differs between
// the two frames.
fn first_difference(now: &Image, later: &Image, area: Rect) -> Option<(u32, u32)> {
    screen_pixels(area).find(|&(x, y)| now.pixel(x, y) != later.pixel(x, y))
}

// A button with a menu, and an area with the same items as its context menu.
struct Menus;

impl Program for Menus {
    type Message = ();

    fn title(&self) -> String {
        "Menus".to_string()
    }

    fn update(&mut self, _message: (), _ui: &mut Context<()>) {}

    fn view(&self, _ui: &mut Ui) -> Tree<()> {
        let items = || vec![MenuItem::new("Open"), MenuItem::new("Save")];
        let mut tree = Tree::new();
        tree.add("Button", Rect::new(100.0, 100.0, 100.0, 32.0), Button::new("Menu").menu(items()));
        tree.add("Area", Rect::new(400.0, 100.0, 600.0, 600.0), View::new().on_input(|_| ())).set_context_menu(items());
        tree
    }
}

// A context menu's items are drawn as a menu's are: their text in the
// primary color, not the disabled one, and the one under the pointer filled.
#[test]
fn a_context_menu_s_items_look_like_a_menu_s() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = Headless::with_theme(Menus, ThemeKind::Light);
    // The darkest pixel in the area, which is of its text, in the light theme.
    let ink = |image: &Image, area: Rect| {
        screen_pixels(area).map(|(x, y)| image.pixel(x, y)[..3].iter().map(|&channel| channel as u32).sum::<u32>()).min().unwrap()
    };
    app.click("Button");
    let image = app.render(&mut gpu).unwrap();
    let of_menu = ink(&image, app.target("Button/Menu/Save"));
    app.click_point(Point::new(1500.0, 1000.0));
    app.right_click("Area");
    let image = app.render(&mut gpu).unwrap();
    save(&image, "ContextMenu");
    let item = app.target("Area/ContextMenu/Save");
    assert_eq!(ink(&image, item), of_menu, "the item's text isn't as dark as a menu's item's");
    // Left of its text, in its padding.
    let (x, y) = (item.x as u32 + 4, item.center().y as u32);
    let plain = logical_pixel(&image, x, y);
    app.move_to("Area/ContextMenu/Save");
    let image = app.render(&mut gpu).unwrap();
    assert_ne!(logical_pixel(&image, x, y), plain, "the item under the pointer isn't filled");
}

// A combo box at the bottom of a scroll area, whose list opens past the
// area's edge.
struct Scrolled;

impl Program for Scrolled {
    type Message = ();

    fn title(&self) -> String {
        "Scrolled".to_string()
    }

    fn update(&mut self, _message: (), _ui: &mut Context<()>) {}

    fn view(&self, ui: &mut Ui) -> Tree<()> {
        let mut tree = Tree::new();
        let viewport = Rect::new(100.0, ui.content_top() + 100.0, 300.0, 100.0);
        tree.container(Some("Area"), viewport, ScrollArea::new(viewport.height), |area| {
            area.add("Pick", Rect::new(viewport.x + 10.0, viewport.bottom() - 40.0, 200.0, 32.0), ComboBox::new(0, &["One", "Two", "Three"]));
        });
        tree
    }
}

// A popup is over everything, so the list of a combo box in a scroll area is
// drawn whole, like its targets are, and isn't cut off at the area's edge.
#[test]
fn a_popup_of_a_widget_in_a_scroll_area_is_drawn_past_the_area_s_edge() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = Headless::new(Scrolled);
    let closed = app.render(&mut gpu).unwrap();
    app.click("Pick");
    let open = app.render(&mut gpu).unwrap();
    save(&open, "PopupInScrollArea");
    let (pick, item) = (app.target("Pick"), app.target("Pick/2"));
    assert!(item.y > pick.bottom() + 8.0, "the item is past the area's edge, 8 pixels under the combo box");
    let (x, y) = (item.x as u32 + 4, item.center().y as u32);
    assert_ne!(logical_pixel(&open, x, y), logical_pixel(&closed, x, y), "the list isn't drawn there");
}

// A drop-down button with a submenu, and the glyphs that WinUI's
// DropDownButton and MenuFlyoutSubItem draw for their chevrons, each drawn
// by itself, in its color, over what it's over.
struct Glyphs;

impl Program for Glyphs {
    type Message = ();

    fn title(&self) -> String {
        "Glyphs".to_string()
    }

    fn update(&mut self, _message: (), _ui: &mut Context<()>) {}

    fn view(&self, ui: &mut Ui) -> Tree<()> {
        let mut tree = Tree::new();
        let theme = ui.theme().clone();
        let items = vec![MenuItem::submenu("More", vec![MenuItem::new("Less")])];
        tree.add("Drop", Rect::new(100.0, 100.0, 80.0, 32.0), Button::icon_only(Icon::Save).menu(items));
        // U+E96E, 8 pixels, in a button's text color over its fill.
        let (fill, text) = (theme.control_fill, theme.text_primary);
        tree.draw(
            Rect::new(300.0, 100.0, 80.0, 32.0),
            Canvas::new(move |painter, rect| {
                painter.rounded(rect, 4.0, fill);
                painter.icon(rect.center(), Icon::ChevronDownSmall, 8.0, text);
            }),
        );
        // U+E974, 12 pixels, in the secondary text color over acrylic.
        let (acrylic, secondary) = (theme.acrylic, theme.text_secondary);
        tree.draw(
            Rect::new(600.0, 300.0, 40.0, 40.0),
            Canvas::new(move |painter, rect| {
                painter.fill(rect, acrylic);
                painter.icon(rect.center(), Icon::ChevronRightMed, 12.0, secondary);
            }),
        );
        tree
    }
}

// Whether the squares of the image around the two logical points, `half`
// logical pixels from each on every side, are the same.
fn same_around(image: &Image, one: Point, other: Point, half: i32) -> bool {
    let (one, other, half) = (one * SCALE, other * SCALE, (half as f32 * SCALE) as i32);
    (-half..half).all(|dy| (-half..half).all(|dx| image.pixel((one.x as i32 + dx) as u32, (one.y as i32 + dy) as u32) == image.pixel((other.x as i32 + dx) as u32, (other.y as i32 + dy) as u32)))
}

// A drop-down button's chevron is U+E96E, as WinUI's DropDownButton's is,
// and a submenu's is U+E974, as MenuFlyoutSubItem's is.
#[test]
fn chevrons_are_winui_s_glyphs() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = Headless::new(Glyphs);
    let image = app.render(&mut gpu).unwrap();
    // The button's content, a 16-pixel icon, 8 more, and the chevron, is in
    // the middle of its padding, 11 on each side.
    let drop = app.target("Drop");
    let content = (drop.width - 22.0 - 32.0) / 2.0;
    let chevron = Point::new(drop.x + 11.0 + content + 16.0 + 8.0 + 4.0, drop.center().y);
    assert!(same_around(&image, chevron, Point::new(340.0, 116.0), 8), "the drop-down button's chevron isn't U+E96E");
    // The submenu's chevron is in its item's padding, 11 from its right.
    app.click("Drop");
    let image = app.render(&mut gpu).unwrap();
    let more = app.target("Drop/Menu/More");
    let chevron = Point::new(more.right() - 11.0 - 6.0, more.center().y);
    save(&crop(&image, Rect::new(more.x, more.y, 700.0 - more.x, 360.0 - more.y), 3), "Chevrons");
    assert!(same_around(&image, chevron, Point::new(620.0, 320.0), 10), "the submenu's chevron isn't U+E974");
}
#[test]
fn the_perf_bar_says_whether_vertical_sync_is_on() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = Headless::new(Page);
    // A second of frames, so that the PerfBar has a frame rate to show.
    app.wait(1.0);
    let on = app.render(&mut gpu).unwrap();
    app.key_with(Modifiers::CONTROL_SHIFT_ALT, Key::F10);
    let off = app.render(&mut gpu).unwrap();
    save(&on, "VerticalSyncOn");
    save(&off, "VerticalSyncOff");
    // "VSync = on" turns to "VSync = off" right after the other stats, which
    // start at the bar's left, so in its left half, and nothing else along
    // the bar changes: only "n " to "ff", two characters of Cascadia Mono, a
    // few logical pixels over 8 each.
    let changed: Vec<u32> = (0..off.width).filter(|&x| (0..PERF_BAR_ROWS).any(|y| off.pixel(x, y) != on.pixel(x, y))).collect();
    let (Some(&first), Some(&last)) = (changed.first(), changed.last()) else {
        panic!("the PerfBar didn't change");
    };
    assert!(last - first < (30.0 * SCALE) as u32, "{first}..={last}");
    assert!(last < off.width / 2, "{first}..={last}");
}

#[test]
fn the_perf_bar_is_black_on_white_in_the_light_theme_and_white_on_black_in_the_dark() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    for kind in [ThemeKind::Light, ThemeKind::Dark] {
        let mut app = Headless::with_theme(Page, kind);
        let image = app.render(&mut gpu).unwrap();
        save(&image, &format!("PerfBar{}", kind.name()));
        let (background, text) = match kind {
            ThemeKind::Light => ([255, 255, 255], [0, 0, 0]),
            ThemeKind::Dark => ([0, 0, 0], [255, 255, 255]),
        };
        // In logical pixels.
        let rgb = |x: u32, y: u32| {
            let [r, g, b, _] = logical_pixel(&image, x, y);
            [r, g, b]
        };
        // Past its text, every row above its divider is its background.
        for y in 0..PERF_BAR_HEIGHT as u32 - 1 {
            assert_eq!(rgb(WINDOW_WIDTH as u32 - 8, y), background, "{} theme, row {y}", kind.name());
        }
        // Its text's strokes reach the text's color.
        let found = screen_pixels(Rect::new(16.0, 0.0, 384.0, PERF_BAR_HEIGHT)).any(|(x, y)| image.pixel(x, y)[..3] == text);
        assert!(found, "{} theme: no pixel of the text is {text:?}", kind.name());
    }
}

struct Unsupported;

impl Program for Unsupported {
    type Message = ();

    fn title(&self) -> String {
        "Unsupported".to_string()
    }

    fn update(&mut self, _message: (), _ui: &mut Context<()>) {}

    fn view(&self, _ui: &mut Ui) -> Tree<()> {
        unsupported_setup(&[
            "The display is 2560 × 1440 pixels. It must be 3840 × 2160.".to_string(),
            "The window's client area is 1920 × 1080 at (0, 0). It must be the whole display, 2560 × 1440 at (0, 0).".to_string(),
        ])
    }
}

const CURSORS: [Cursor; 10] = Cursor::ALL;

// A widget that asks for a cursor while the pointer is on it.
struct Shape(Cursor);

impl Widget<()> for Shape {
    fn kind(&self) -> &'static str {
        "Shape"
    }

    fn sense(&self) -> Option<Sense> {
        Some(Sense::VIEW)
    }

    fn cursor(&self, _ui: &Interface, hovered: bool, held: bool) -> Option<Cursor> {
        (hovered || held).then_some(self.0)
    }
}

// A row of widgets, one for each cursor.
struct Shapes;

impl Program for Shapes {
    type Message = ();

    fn title(&self) -> String {
        "Shapes".to_string()
    }

    fn update(&mut self, _message: (), _ui: &mut Context<()>) {}

    fn view(&self, _ui: &mut Ui) -> Tree<()> {
        let mut tree = Tree::new();
        for (index, cursor) in CURSORS.into_iter().enumerate() {
            tree.add(&format!("Shape{index}"), Rect::new(100.0 + index as f32 * 150.0, 200.0, 100.0, 100.0), Shape(cursor));
        }
        tree
    }
}

// The logical area of the image, each of the screen's pixels in it made a
// square of `zoom` pixels.
fn crop(image: &Image, area: Rect, zoom: u32) -> Image {
    let area = area.scale(SCALE).round();
    let (width, height) = (area.width as u32 * zoom, area.height as u32 * zoom);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let at = (((area.y as u32 + y / zoom) * image.width + area.x as u32 + x / zoom) * 4) as usize;
            pixels.extend_from_slice(&image.pixels[at..at + 4]);
        }
    }
    Image { width, height, pixels }
}

// Images side by side, which are all as high.
fn side_by_side(images: &[Image]) -> Image {
    let height = images[0].height;
    let width = images.iter().map(|image| image.width).sum();
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for image in images {
            let row = (y * image.width * 4) as usize;
            pixels.extend_from_slice(&image.pixels[row..row + (image.width * 4) as usize]);
        }
    }
    Image { width, height, pixels }
}

// The window draws its own pointer while it keeps Windows' cursor, hidden,
// in the shape that the widget under it asks for, in the theme's accent,
// without an outline in text_on_accent, unlike Windows' cursors, and only
// near its hot spot. Once it lets the cursor go, as focus goes, Windows' cursor shows,
// and the window draws none.
#[test]
fn the_pointer_is_drawn_in_the_shape_that_the_widget_under_it_asks_for_while_the_window_keeps_the_cursor() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut problems = Vec::new();
    for kind in [ThemeKind::Light, ThemeKind::Dark] {
        let mut app = Headless::with_theme(Shapes, kind);
        app.draw_pointer(true);
        let theme = Theme::new(kind);
        let (fill, outline) = (theme.accent.to_bytes(), theme.text_on_accent.to_bytes());
        let mut shapes = Vec::new();
        for (index, cursor) in CURSORS.into_iter().enumerate() {
            let name = format!("Shape{index}");
            app.draw_pointer(true).move_to(&name);
            assert_eq!(app.ui.cursor(), cursor);
            let with = app.render(&mut gpu).unwrap();
            app.draw_pointer(false);
            let without = app.render(&mut gpu).unwrap();
            let at = app.target(&name).center();
            let near = Rect::new(at.x - 13.0, at.y - 13.0, 31.0, 34.0);
            // Below the PerfBar, whose stats change from frame to frame.
            let mut changed = Vec::new();
            for y in PERF_BAR_ROWS..with.height {
                for x in 0..with.width {
                    if with.pixel(x, y) != without.pixel(x, y) {
                        changed.push((x, y));
                    }
                }
            }
            let screen_near = near.scale(SCALE);
            let outside: Vec<_> = changed.iter().filter(|(x, y)| !screen_near.contains(gui_1::Point::new(*x as f32, *y as f32))).collect();
            let filled = changed.iter().any(|&(x, y)| close(with.pixel(x, y), fill));
            let outlined = changed.iter().any(|&(x, y)| close(with.pixel(x, y), outline));
            if changed.is_empty() || !outside.is_empty() || !filled || outlined {
                problems.push(format!(
                    "{} theme, {cursor:?}: {} pixels, {:?} away from the hot spot, filled {filled}, outlined {outlined}",
                    kind.name(),
                    changed.len(),
                    &outside[..outside.len().min(5)],
                ));
            }
            shapes.push(crop(&with, near, 4));
        }
        // Saved before the checks, to see what failed.
        save(&side_by_side(&shapes), &format!("Pointers{}", kind.name()));
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

// The pointer is anywhere, in parts of a pixel, and it's drawn where it is,
// like a triangle whose corners are anywhere, not on the pixels' grid: half a
// pixel to the right, it's drawn neither where it was nor a whole pixel
// further.
#[test]
fn the_pointer_is_drawn_where_it_is_in_parts_of_a_pixel() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = Headless::new(Shapes);
    app.draw_pointer(true);
    let at = app.target("Shape0").center();
    app.move_point(at);
    let whole = app.render(&mut gpu).unwrap();
    app.move_point(gui_1::Point::new(at.x + 0.5, at.y));
    let half = app.render(&mut gpu).unwrap();
    save(&crop(&half, Rect::new(at.x - 4.0, at.y - 4.0, 24.0, 24.0), 6), "PointerHalfPixel");
    let area = Rect::new(at.x - 4.0, at.y - 4.0, 24.0, 24.0);
    // In the screen's pixels, which half a logical pixel is less than one of.
    let differs = |shift: u32| screen_pixels(area).any(|(x, y)| half.pixel(x, y) != whole.pixel(x - shift, y));
    assert!(differs(0), "drawn where it was, on the pixel it's in");
    assert!(differs(1), "drawn a whole pixel further");
}

#[test]
fn an_unsupported_setup_says_what_is_wrong() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = Headless::with_size(Unsupported, ThemeKind::Light, gui_1::Size::new(1280.0, 720.0));
    let image = app.render(&mut gpu).unwrap();
    save(&image, "UnsupportedSetup");
    // The window's corner is the background, and the box's middle has the
    // critical background in it.
    let theme = Theme::light();
    assert!(close(logical_pixel(&image, 5, 5), theme.background.to_bytes()));
    let critical = theme.critical_background.to_bytes();
    let found = (0..1280).step_by(8).any(|x| close(logical_pixel(&image, x, 360), critical));
    assert!(found);
}
