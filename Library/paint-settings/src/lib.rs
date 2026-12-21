// SimplePaint materials in JSON, in the format that README.md shows.

use json::Value;
use simple_paint::{Parameters, validate_parameters};

const NAMES: [&str; 6] = [
    "BaseColor",
    "Brightness",
    "Shift",
    "RotationDegrees",
    "DarkPoint",
    "LightPoint",
];

// A member that's missing keeps its value from `defaults`.
pub fn parse(value: &Value, defaults: &Parameters) -> Result<Parameters, String> {
    let Value::Object(members) = value else {
        return Err(format!(
            "must be an object with {}, not {}",
            NAMES.join(", "),
            value.describe()
        ));
    };
    let mut parameters = *defaults;
    for (name, value) in members {
        let number = |value: &Value| match value {
            Value::Number(number) => Ok(*number),
            _ => Err(format!("{name} must be a number, not {}", value.describe())),
        };
        match name.as_str() {
            "BaseColor" => match value {
                Value::Array(channels) if channels.len() == 3 => {
                    for (channel, value) in channels.iter().enumerate() {
                        parameters.base_color_srgb[channel] = number(value)?;
                    }
                }
                _ => {
                    return Err(format!(
                        "BaseColor must be a list of 3 numbers, red, green and blue, not {}",
                        value.describe()
                    ));
                }
            },
            "Brightness" => parameters.brightness = number(value)?,
            "Shift" => parameters.shift = number(value)?,
            "RotationDegrees" => parameters.rotation_degrees = number(value)?,
            "DarkPoint" => parameters.dark_point = number(value)?,
            "LightPoint" => parameters.light_point = number(value)?,
            _ => {
                return Err(format!(
                    "{name} isn't a SimplePaint setting. They're {}.",
                    NAMES.join(", ")
                ));
            }
        }
    }
    validate_parameters(&parameters).map_err(|error| error.0)?;
    Ok(parameters)
}

pub fn to_value(parameters: &Parameters) -> Value {
    json::object([
        ("BaseColor", parameters.base_color_srgb.into()),
        ("Brightness", parameters.brightness.into()),
        ("Shift", parameters.shift.into()),
        ("RotationDegrees", parameters.rotation_degrees.into()),
        ("DarkPoint", parameters.dark_point.into()),
        ("LightPoint", parameters.light_point.into()),
    ])
}

// The lines after the first are indented by `indent` more spaces, for nesting
// in a settings file.
pub fn format(parameters: &Parameters, indent: usize) -> String {
    let outer = " ".repeat(indent);
    let mut text = String::new();
    for (index, line) in to_value(parameters).to_json().lines().enumerate() {
        if index > 0 {
            text += "\n";
            text += &outer;
        }
        text += line;
    }
    text
}
