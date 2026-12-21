use gui_1::Settings;

pub struct DemoSettings {
    // As a fraction of full deflection.
    pub rumble_dead_zone: f32,
}

impl DemoSettings {
    pub fn read(settings: &mut Settings) -> DemoSettings {
        // Less than 1, as the strength grows from the dead zone's edge to the
        // stick's.
        let dead_zone = settings.number("RumbleTestInnerDeadZone", 0.1, |number| {
            if (0.0..1.0).contains(&number) {
                Ok(())
            } else {
                Err(format!("must be a number from 0 to less than 1, not {number}"))
            }
        });
        DemoSettings {
            rumble_dead_zone: dead_zone as f32,
        }
    }
}
