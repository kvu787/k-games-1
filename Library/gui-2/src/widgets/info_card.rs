// The card that a test program shows at the window's bottom left, which F2
// shows and hides.

use crate::application::program::Notice;
use crate::core::interface::Ui;
use crate::core::tree::Tree;
use crate::design::tokens::CORNER_MARGIN;
use crate::drawing::geometry::Rect;
use crate::input::devices::Key;
use crate::input::events::Input;
use crate::widgets::card::Card;
use crate::widgets::text::Text;

pub struct InfoCard<'a> {
    pub title: &'a str,
    pub description: &'a str,
    // Each a label and its value, after the display's.
    pub rows: &'a [(&'a str, &'a str)],
    // Each a key and what it does, after the library's.
    pub keys: &'a [(&'a str, &'a str)],
}

impl InfoCard<'_> {
    pub const NAME: &'static str = "InfoCard";
    pub const LIBRARY_KEYS: [(&'static str, &'static str); 1] = [("F2", "Hide this")];

    pub fn toggled(input: &Input) -> bool {
        input.key_pressed(Key::F2)
    }

    // Each line's name, which scripts find it by, and what it says.
    pub fn lines(&self, ui: &Ui) -> Vec<(String, String)> {
        let environment = ui.environment();
        let display = format!("{} {}", environment.display, environment.display_name);
        let mut lines = vec![self.title.to_string(), self.description.to_string()];
        lines.push(format!("GPU = {}", environment.gpu));
        lines.push(format!("Display = {}", display.trim()));
        lines.extend(self.rows.iter().map(|(label, value)| format!("{label} = {value}")));
        let keys = |keys: &[(&str, &str)]| keys.iter().map(|(key, action)| format!("{key} = {action}")).collect::<Vec<_>>().join(" | ");
        lines.push(keys(&InfoCard::LIBRARY_KEYS));
        if !self.keys.is_empty() {
            lines.push(keys(self.keys));
        }
        let mut lines: Vec<(String, String)> = lines.into_iter().enumerate().map(|(index, line)| (format!("{}/{index}", InfoCard::NAME), line)).collect();
        lines.extend(ui.notices().iter().enumerate().map(|(index, notice)| (format!("Notice/{index}"), notice_line(notice))));
        lines
    }
}

fn notice_line(notice: &Notice) -> String {
    format!("{}: {}", notice.title, notice.message)
}

impl Tree {
    pub fn info_card(&mut self, ui: &Ui, contents: &InfoCard) {
        let lines = contents.lines(ui);
        let fonts = ui.fonts();
        let size = Card::size_around(fonts.measure_lines(lines.iter().map(|(_, line)| line.as_str())));
        let line_height = fonts.line_height();
        let glyph_height = fonts.glyph_height();
        let window = ui.size();
        let rect = Rect::new(CORNER_MARGIN, window.height - CORNER_MARGIN - size.height, size.width, size.height);
        let element = self.card(Some(InfoCard::NAME), rect, |tree, content| {
            for (index, (name, line)) in lines.into_iter().enumerate() {
                let at = Rect::new(content.x, content.y + index as f32 * line_height, content.width, glyph_height);
                tree.add(&name, at, Text::new(line));
            }
        });
        element.set_label(contents.title);
    }
}
