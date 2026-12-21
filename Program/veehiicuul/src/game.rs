use std::path::Path;

use json::Value;

use crate::camera::{self, Camera};
use crate::collision::Footprint;
use crate::controls::Controls;
use crate::document::Document;
use crate::driving::{Car, DeadZones, drive};
use crate::models::Models;
use crate::scene::Scene;
use crate::settings::GameSettings;
use crate::track::{Shape, Track};
use crate::vehicles::Vehicle;

// For this many seconds after the car is put at the start, the controls don't
// move it, so that the player can let go first.
pub const PAUSE: f64 = 0.35;
// The longest that the car moves in one frame, in seconds, for a frame that
// comes late. Each frame moves the car once, by the frame's own time: fixed
// steps would fit a varying number in each frame, and the car would judder.
pub const LONGEST_FRAME: f64 = 0.1;

pub struct Game {
    pub document: Document,
    pub models: Models,
    pub dead_zones: DeadZones,
    pub scene: usize,
    pub vehicle: usize,
    pub car: Car,
    pub camera: Camera,
    pub crashes: u32,
    pub show_card: bool,
    // In seconds.
    restarted: f64,
    last: Option<f64>,
    shape: Shape,
    shape_of: Track,
}

impl Game {
    // Starts in the first scene or with the first vehicle, with a notice, if
    // the settings name one that isn't there.
    pub fn new(document: Document, models: Models, settings: &GameSettings, notices: &mut Vec<String>) -> Game {
        let scene = document
            .scenes
            .iter()
            .position(|scene| scene.name.eq_ignore_ascii_case(&settings.scene))
            .unwrap_or_else(|| {
                notices.push(format!(
                    "Scene is {}, which isn't in Scenes, so the game starts in {}.",
                    settings.scene, document.scenes[0].name
                ));
                0
            });
        let vehicle = document.vehicles.find(&settings.vehicle).unwrap_or_else(|| {
            notices.push(format!(
                "Vehicle is {}, which isn't in Vehicles.json, so the game starts with {}.",
                settings.vehicle, document.vehicles.list[0].name
            ));
            0
        });
        let track = document.scenes[scene].track.clone();
        let mut game = Game {
            shape: track.shape(),
            shape_of: track,
            document,
            models,
            dead_zones: settings.dead_zones,
            scene,
            vehicle,
            car: Car::default(),
            camera: Camera {
                follow: settings.follow,
                height: 0.0,
            },
            crashes: 0,
            show_card: true,
            restarted: f64::NEG_INFINITY,
            last: None,
        };
        game.camera.height = game.default_height();
        game.put_at_start(f64::NEG_INFINITY);
        game
    }

    pub fn load(folder: &Path, settings: &GameSettings, notices: &mut Vec<String>) -> Result<Game, String> {
        let models = Models::load(&folder.join("Models"))?;
        let document = Document::load(folder, &models)?;
        Ok(Game::new(document, models, settings, notices))
    }

    pub fn current_scene(&self) -> &Scene {
        &self.document.scenes[self.scene]
    }

    pub fn current_vehicle(&self) -> &Vehicle {
        &self.document.vehicles.list[self.vehicle]
    }

    pub fn footprint(&self) -> Footprint {
        self.current_vehicle().footprint
    }

    pub fn shape(&mut self) -> &Shape {
        let track = &self.document.scenes[self.scene].track;
        if *track != self.shape_of {
            self.shape = track.shape();
            self.shape_of = track.clone();
        }
        &self.shape
    }

    // As of the last call to `shape`.
    pub fn last_shape(&self) -> &Shape {
        &self.shape
    }

    // The camera's height before the player zooms.
    pub fn default_height(&self) -> f64 {
        let scene = self.current_scene();
        let height = if self.camera.follow { scene.follow_height } else { scene.camera_height };
        height.clamp(camera::LOWEST, camera::HIGHEST)
    }

    pub fn camera_center(&self) -> [f64; 2] {
        if self.camera.follow {
            self.car.position
        } else {
            self.current_scene().camera_center
        }
    }

    pub fn paused(&self) -> bool {
        self.last.is_some_and(|last| last - self.restarted <= PAUSE)
    }

    // Restarts the clock after time that the game didn't run, so that the next
    // frame moves the car by its own time only.
    pub fn resume(&mut self, seconds: f64) {
        self.last = Some(seconds);
    }

    pub fn put_at_start(&mut self, seconds: f64) {
        let start = self.current_scene().track.start;
        self.car = Car {
            position: start.position,
            heading: start.radians(),
            velocity: [0.0, 0.0],
        };
        self.restarted = seconds;
    }

    pub fn go_to_scene(&mut self, scene: usize, seconds: f64) {
        self.scene = scene.min(self.document.scenes.len() - 1);
        self.camera.height = self.default_height();
        self.put_at_start(seconds);
    }

    pub fn keep_in_document(&mut self) {
        self.scene = self.scene.min(self.document.scenes.len() - 1);
        self.vehicle = self.vehicle.min(self.document.vehicles.list.len() - 1);
    }

    // For undo and redo. If the document brings back another scene or vehicle,
    // the car goes back to the start. Returns the document it replaces.
    pub fn replace_document(&mut self, document: Document, seconds: f64) -> Document {
        let scene = self.current_scene().name.clone();
        let vehicle = self.current_vehicle().name.clone();
        let replaced = std::mem::replace(&mut self.document, document);
        self.keep_in_document();
        if self.current_scene().name != scene {
            self.go_to_scene(self.scene, seconds);
        } else if self.current_vehicle().name != vehicle {
            self.put_at_start(seconds);
        }
        replaced
    }

    // A frame's steps before its last come at the time of the last frame, so
    // they move nothing, but what a control does once, like a restart, happens.
    pub fn update(&mut self, controls: &Controls, seconds: f64) {
        let step = self.last.map_or(0.0, |last| (seconds - last).clamp(0.0, LONGEST_FRAME));
        self.last = Some(seconds);
        if controls.toggle_card {
            self.show_card = !self.show_card;
        }
        if controls.toggle_camera {
            self.camera.follow = !self.camera.follow;
            self.camera.height = self.default_height();
        }
        if controls.default_zoom {
            self.camera.height = self.default_height();
        }
        let zoomed = (self.camera.height - controls.zoom * camera::ZOOM_SPEED * step) / camera::NOTCH.powf(controls.notches);
        self.camera.height = zoomed.clamp(camera::LOWEST, camera::HIGHEST);
        if controls.scene != 0 {
            let count = self.document.scenes.len() as i32;
            let scene = (self.scene as i32 + controls.scene).rem_euclid(count) as usize;
            self.go_to_scene(scene, seconds);
        }
        if controls.vehicle != 0 {
            let count = self.document.vehicles.list.len() as i32;
            self.vehicle = (self.vehicle as i32 + controls.vehicle).rem_euclid(count) as usize;
            self.put_at_start(seconds);
        }
        if controls.restart {
            self.put_at_start(seconds);
        }
        if !self.paused() && step > 0.0 {
            let push = camera::to_ground(controls.push);
            let acceleration = self.current_vehicle().acceleration;
            let footprint = self.footprint();
            drive(&mut self.car, push, controls.brake, &acceleration, &self.dead_zones, step);
            let car = self.car;
            if self.shape().edges.touch(&footprint, car.position, car.heading) {
                self.crashes += 1;
                self.put_at_start(seconds);
            }
        }
    }

    pub fn state(&self) -> Vec<(&'static str, Value)> {
        vec![
            ("Scene", self.current_scene().name.clone().into()),
            ("Vehicle", self.current_vehicle().name.clone().into()),
            ("Position", self.car.position.into()),
            ("Heading", self.car.heading.to_degrees().into()),
            ("Velocity", self.car.velocity.into()),
            ("Speed", self.car.speed().into()),
            ("Paused", self.paused().into()),
            ("Camera", if self.camera.follow { "Follow" } else { "Fixed" }.into()),
            ("ViewHeight", self.camera.height.into()),
            ("Crashes", self.crashes.into()),
            ("CardShown", self.show_card.into()),
        ]
    }
}
