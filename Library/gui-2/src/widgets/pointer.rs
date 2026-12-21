// The pointer that the interface draws while the window keeps Windows' cursor
// hidden. Its hot spot is the sprite's top left corner, which is anywhere
// between the screen's pixels.

use std::path::{Path, PathBuf};

use aseprite::Canvas;

use crate::drawing::sprite::Sprite;

pub fn cursor_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("sprites/cursor.aseprite")
}

#[derive(Clone, Debug)]
pub struct PointerSprite(Sprite);

impl PointerSprite {
    pub fn load(path: &Path) -> Result<PointerSprite, String> {
        let canvas = aseprite::load(path)?;
        PointerSprite::from_canvas(&canvas).map_err(|error| format!("{} has no pointer that can be drawn: {error}", path.display()))
    }

    pub fn from_canvas(canvas: &Canvas) -> Result<PointerSprite, String> {
        Sprite::from_canvas(canvas).map(PointerSprite)
    }

    pub(crate) fn sprite(&self) -> &Sprite {
        &self.0
    }
}
