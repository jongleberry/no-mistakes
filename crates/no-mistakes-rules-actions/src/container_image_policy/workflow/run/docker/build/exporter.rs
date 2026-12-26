//! Effective BuildKit exporters for deciding whether a tag enters Docker's store.

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::container_image_policy::workflow::run) enum LocalWrite {
    Yes,
    No,
    Unknown,
}

#[derive(Default)]
pub(super) struct Exporters {
    explicit: bool,
    docker: bool,
    unknown: bool,
}

impl Exporters {
    pub(super) fn load(&mut self, value: Option<&str>) {
        match boolean(value) {
            Some(true) => self.docker = true,
            Some(false) => {}
            None => self.unknown = true,
        }
    }

    pub(super) fn push(&mut self, value: Option<&str>) {
        if boolean(value) != Some(false) {
            self.explicit = true;
        }
    }

    pub(super) fn output(&mut self, value: Option<String>) {
        self.explicit = true;
        match value.as_deref().map(exported) {
            Some(Export::Docker) => self.docker = true,
            Some(Export::Other) => {}
            Some(Export::Unknown) | None => self.unknown = true,
        }
    }

    pub(super) fn uncertain(&mut self) {
        self.unknown = true;
    }

    pub(super) fn finish(self, default_write: LocalWrite) -> LocalWrite {
        if self.docker {
            return LocalWrite::Yes;
        }
        if self.unknown {
            return LocalWrite::Unknown;
        }
        if self.explicit {
            return LocalWrite::No;
        }
        default_write
    }
}

enum Export {
    Docker,
    Other,
    Unknown,
}

fn exported(value: &str) -> Export {
    let fields = csv_fields(value);
    let Some(kind) = fields.iter().find_map(|field| field.strip_prefix("type=")) else {
        return Export::Unknown;
    };
    match kind {
        "docker" => {
            if fields.iter().any(|field| field.starts_with("dest=")) {
                Export::Other
            } else {
                Export::Docker
            }
        }
        "cacheonly" | "local" | "oci" | "registry" | "tar" => Export::Other,
        _ => Export::Unknown,
    }
}

pub(super) fn boolean(value: Option<&str>) -> Option<bool> {
    match value {
        None | Some("1" | "t" | "T" | "TRUE" | "true" | "True") => Some(true),
        Some("0" | "f" | "F" | "FALSE" | "false" | "False") => Some(false),
        _ => None,
    }
}

fn csv_fields(value: &str) -> Vec<&str> {
    let mut fields = Vec::new();
    let mut start = 0;
    let mut quoted = false;
    for (index, ch) in value.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            ',' if !quoted => {
                fields.push(&value[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    fields.push(&value[start..]);
    fields
}
