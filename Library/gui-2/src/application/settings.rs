// A program's settings file, Settings.json. A missing file is written with
// every setting's default. One that exists is never changed, even if it can't
// be read.

use std::path::{Path, PathBuf};

use json::Value;

use crate::platform::cursor::CursorMode;

// The settings that every program has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommonSettings {
    pub cursor: CursorMode,
    pub reflex_boost: bool,
}

impl CommonSettings {
    pub fn read(settings: &mut Settings) -> CommonSettings {
        let cursor = settings.choice_of("Cursor", CursorMode::GameInput, &CursorMode::ALL, CursorMode::name);
        let reflex_boost = settings.boolean("ReflexBoost", crate::application::reflex::REFLEX_BOOST);
        CommonSettings { cursor, reflex_boost }
    }
}

pub struct Settings {
    path: PathBuf,
    members: Option<Vec<(String, Value)>>,
    existed: bool,
    defaults: Vec<(String, Value)>,
    problems: Vec<String>,
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        let mut settings = Settings {
            path: path.to_path_buf(),
            members: None,
            existed: true,
            defaults: Vec::new(),
            problems: Vec::new(),
        };
        match std::fs::read_to_string(path) {
            Ok(text) => return Settings::parse(path, &text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => settings.existed = false,
            Err(error) => settings.problems.push(format!("Couldn't read it: {error}. Every setting has its default.")),
        }
        settings
    }

    // For tests.
    pub fn from_text(text: &str) -> Settings {
        Settings::parse(Path::new(""), text)
    }

    fn parse(path: &Path, text: &str) -> Settings {
        let mut settings = Settings {
            path: path.to_path_buf(),
            members: None,
            existed: true,
            defaults: Vec::new(),
            problems: Vec::new(),
        };
        match json::parse(text) {
            Ok(Value::Object(members)) => settings.members = Some(members),
            Ok(other) => settings.problems.push(format!("It must be an object, not {}. Every setting has its default.", other.describe())),
            Err(error) => settings.problems.push(format!(
                "It isn't valid JSON, at line {}, column {}: {}. Every setting has its default.",
                error.line, error.column, error.message
            )),
        }
        settings
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    // `parse` says what's wrong with a value. `default` must parse.
    pub fn value<T>(&mut self, name: &str, default: Value, parse: impl Fn(&Value) -> Result<T, String>) -> T {
        let fallback = parse(&default).unwrap_or_else(|error| panic!("the default of {name} is invalid: {error}"));
        self.defaults.push((name.to_string(), default));
        let found = self.members.as_ref().and_then(|members| members.iter().find(|(member, _)| member == name));
        let Some((_, value)) = found else {
            return fallback;
        };
        match parse(value) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.problems.push(format!("{name} {}, so it's the default.", error.trim_end_matches('.')));
                fallback
            }
        }
    }

    pub fn boolean(&mut self, name: &str, default: bool) -> bool {
        self.value(name, Value::Bool(default), |value| match value {
            Value::Bool(value) => Ok(*value),
            other => Err(format!("must be true or false, not {}", other.describe())),
        })
    }

    // Whatever its case, and returned as `choices` has it.
    fn choice(&mut self, name: &str, default: &str, choices: &[&str]) -> String {
        self.value(name, Value::from(default), |value| match value {
            Value::String(text) => choices
                .iter()
                .find(|choice| choice.eq_ignore_ascii_case(text))
                .map(|choice| choice.to_string())
                .ok_or_else(|| format!("must be {}, not \"{text}\"", list_choices(choices))),
            other => Err(format!("must be {}, not {}", list_choices(choices), other.describe())),
        })
    }

    pub fn choice_of<T: Copy>(&mut self, name: &str, default: T, choices: &[T], choice_name: impl Fn(T) -> &'static str) -> T {
        let names: Vec<&str> = choices.iter().map(|choice| choice_name(*choice)).collect();
        let chosen = self.choice(name, choice_name(default), &names);
        choices.iter().copied().find(|choice| choice_name(*choice) == chosen).unwrap_or(default)
    }

    pub fn write_if_missing(&self) -> std::io::Result<()> {
        if self.existed || self.path.as_os_str().is_empty() {
            return Ok(());
        }
        std::fs::write(&self.path, Value::Object(self.defaults.clone()).to_json() + "\n")
    }
}

fn list_choices(choices: &[&str]) -> String {
    match choices {
        [] => String::new(),
        [only] => format!("\"{only}\""),
        [rest @ .., last] => {
            let rest: Vec<String> = rest.iter().map(|choice| format!("\"{choice}\"")).collect();
            format!("{} or \"{last}\"", rest.join(", "))
        }
    }
}
