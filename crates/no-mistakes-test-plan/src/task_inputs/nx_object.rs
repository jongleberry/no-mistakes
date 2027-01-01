//! The object form of an Nx input.

use super::nx_cross::{CrossInput, DepInput};
use super::nx_expand::Expansion;
use serde_json::{Map, Value};

/// Object keys that name no file of another project.
const NOT_FILES: [&str; 5] = [
    "env",
    "runtime",
    "externalDependencies",
    "dependentTasksOutputFiles",
    "workingDirectory",
];

impl Expansion<'_> {
    pub(super) fn object(&mut self, map: &Map<String, Value>) {
        let text = |key: &str| map.get(key).and_then(Value::as_str);
        let dependencies = map.get("dependencies");
        let cross = map.contains_key("projects")
            || dependencies.is_some_and(|value| value != &Value::Bool(false));
        if !cross {
            if let Some(fileset) = text("fileset") {
                return self.fileset(fileset);
            }
            if let Some(input) = text("input") {
                return self.string(input);
            }
            if let Some(json) = text("json") {
                if map.contains_key("fields") || map.contains_key("excludeFields") {
                    self.warn(format!(
                        "Nx hashes only some fields of `{json}` in `{}`; selecting on any change \
                         to it",
                        self.file
                    ));
                }
                return self.fileset(json);
            }
        } else if dependencies.is_none_or(Value::is_boolean) {
            let of_dependencies = dependencies == Some(&Value::Bool(true));
            if let Some(fileset) = text("fileset") {
                if map.contains_key("projects") {
                    self.warn(format!(
                        "Nx ignores `projects` next to `fileset` in `{}`",
                        self.file
                    ));
                }
                if of_dependencies {
                    let input = DepInput::Fileset(fileset.to_string());
                    return self.other_project(CrossInput::Dependencies(input));
                }
                return self.fileset(fileset);
            }
            if let Some(input) = text("input") {
                return self.input(input, map.get("projects"), of_dependencies);
            }
        }
        let keys: Vec<&str> = map.keys().map(String::as_str).collect();
        let message = format!("unsupported Nx input object ({})", keys.join(", "));
        if cross && !keys.iter().any(|key| NOT_FILES.contains(key)) {
            self.unresolved(&message);
        } else {
            self.warn(format!("{message} in `{}`", self.file));
        }
    }

    /// `{ "input": …, "projects": …, "dependencies": … }`.
    fn input(&mut self, input: &str, projects: Option<&Value>, dependencies: bool) {
        let Some(projects) = projects else {
            if dependencies {
                let input = DepInput::Named(input.to_string());
                self.other_project(CrossInput::Dependencies(input));
            } else {
                self.string(input);
            }
            return;
        };
        let patterns = match projects {
            Value::String(one) => Some(vec![one.as_str()]),
            Value::Array(many) => many.iter().map(Value::as_str).collect(),
            _ => None,
        };
        let Some(patterns) = patterns else {
            return self.unresolved("`projects` is not a name or a list of names");
        };
        for pattern in &patterns {
            match *pattern {
                "self" | "{self}" => self.string(input),
                "dependencies" | "{dependencies}" => {
                    let input = DepInput::Named(input.to_string());
                    self.other_project(CrossInput::Dependencies(input));
                }
                _ => {}
            }
        }
        self.other_project(CrossInput::Projects {
            patterns: patterns
                .iter()
                .filter(|pattern| !pattern.is_empty())
                .map(ToString::to_string)
                .collect(),
            input: input.to_string(),
            dependencies,
        });
    }
}
