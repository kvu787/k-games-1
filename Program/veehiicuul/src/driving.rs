// The car has no mass, grip or steering wheel: a push speeds it up toward
// where the player wants it to go, and it always faces the way that it moves.

// In units per second per second. The brake slows the car at `reverse`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Acceleration {
    pub forward: f64,
    pub reverse: f64,
    pub left: f64,
    pub right: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Car {
    pub position: [f64; 2],
    // In radians from +Z toward +X.
    pub heading: f64,
    pub velocity: [f64; 2],
}

impl Car {
    pub fn speed(&self) -> f64 {
        self.velocity[0].hypot(self.velocity[1])
    }
}

// A value inside `inner` is 0, one past `outer` is 1, and one between them is
// scaled to cover 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeadZone {
    pub inner: f64,
    pub outer: f64,
}

impl DeadZone {
    pub fn apply(&self, value: f64) -> f64 {
        let magnitude = value.abs();
        if magnitude < self.inner {
            return 0.0;
        }
        let scaled = if magnitude > self.outer {
            1.0
        } else {
            (magnitude - self.inner) / (self.outer - self.inner)
        };
        scaled.copysign(value)
    }
}

// Along the car's own directions. Pushing exactly ahead is harder than pushing
// exactly to the side, so the sideways one is wider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeadZones {
    pub sideways: DeadZone,
    pub forward_and_back: DeadZone,
}

impl Default for DeadZones {
    fn default() -> Self {
        DeadZones {
            sideways: DeadZone {
                inner: 0.10,
                outer: 0.95,
            },
            forward_and_back: DeadZone {
                inner: 0.05,
                outer: 0.95,
            },
        }
    }
}

// Below this speed, in units per second, the brake stops the car.
const STOPPED: f64 = 0.01;

// `push` is on the ground along X and Z, about 1 long at most, and `brake` is
// from 0 to 1. While the player brakes, the push does nothing.
pub fn drive(
    car: &mut Car,
    push: [f64; 2],
    brake: f64,
    acceleration: &Acceleration,
    dead_zones: &DeadZones,
    seconds: f64,
) {
    let (sin, cos) = car.heading.sin_cos();
    if brake == 0.0 {
        // Along the car's own directions, so that the dead zones make a push
        // that's nearly ahead exactly ahead.
        let [x, z] = push;
        let mut left = dead_zones.sideways.apply(x * cos - z * sin);
        let mut ahead = dead_zones.forward_and_back.apply(x * sin + z * cos);
        let length = left.hypot(ahead);
        if length > 1.0 {
            left /= length;
            ahead /= length;
        }
        left *= if left < 0.0 { acceleration.right } else { acceleration.left };
        ahead *= if ahead < 0.0 { acceleration.reverse } else { acceleration.forward };
        car.velocity[0] += seconds * (left * cos + ahead * sin);
        car.velocity[1] += seconds * (ahead * cos - left * sin);
    } else {
        let speed = car.speed();
        let slowing = acceleration.reverse * brake * seconds;
        car.velocity = if speed < STOPPED || slowing >= speed {
            [0.0, 0.0]
        } else {
            car.velocity.map(|component| component * (speed - slowing) / speed)
        };
    }
    if car.velocity != [0.0, 0.0] {
        car.heading = car.velocity[0].atan2(car.velocity[1]);
    }
    car.position[0] += car.velocity[0] * seconds;
    car.position[1] += car.velocity[1] * seconds;
}
