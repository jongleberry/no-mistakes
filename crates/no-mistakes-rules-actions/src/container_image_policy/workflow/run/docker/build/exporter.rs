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
    load: Load,
    unknown: bool,
}

#[derive(Default, PartialEq, Eq)]
enum Load {
    #[default]
    Unset,
    Enabled,
    Disabled,
    Unknown,
}

impl Exporters {
    pub(super) fn load(&mut self, value: Option<&str>) {
        self.load = match boolean(value) {
            Some(true) => Load::Enabled,
            Some(false) => Load::Disabled,
            None => Load::Unknown,
        };
    }

    pub(super) fn push(&mut self, value: Option<&str>) {
        match boolean(value) {
            Some(false) => {}
            Some(true) => self.explicit = true,
            None => {
                self.explicit = true;
                self.unknown = true;
            }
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
        if self.docker || self.load == Load::Enabled {
            return LocalWrite::Yes;
        }
        if self.unknown || self.load == Load::Unknown {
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
    let Some(fields) = csv_fields(value) else {
        return Export::Unknown;
    };
    let Some(kind) = fields.iter().find_map(|field| field.strip_prefix("type=")) else {
        return Export::Unknown;
    };
    match kind {
        "docker" => {
            if fields.iter().any(|field| field.starts_with("dest=")) {
                Export::Other
            } else if fields.iter().any(|field| field.starts_with("context=")) {
                Export::Unknown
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

fn csv_fields(value: &str) -> Option<Vec<String>> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(value.as_bytes());
    let record = reader.records().next()?.ok()?;
    Some(record.iter().map(str::to_owned).collect())
}
