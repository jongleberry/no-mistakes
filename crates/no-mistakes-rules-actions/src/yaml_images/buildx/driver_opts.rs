/// The `driver-opts` of one builder node, as far as they concern its image.
#[derive(Default)]
pub(super) struct DriverOpts {
    pub(super) images: Vec<String>,
    /// Lines with an expression that may set `image=`.
    pub(super) unreadable: Vec<String>,
    pub(super) rootless: bool,
}

impl DriverOpts {
    pub(super) fn names_no_image(&self) -> bool {
        self.images.is_empty() && self.unreadable.is_empty()
    }

    /// The action passes each line as one `--driver-opt`, and buildx reads
    /// that as comma-separated `key=value` fields.
    pub(super) fn add(&mut self, line: &str) {
        let line = line.trim();
        if line.contains("${{") {
            // A comma inside an expression is not a field separator.
            match line.split_once('=') {
                Some(("image", value)) => self.images.push(value.trim().to_owned()),
                Some((key, _)) if !key.contains("${{") => self.rootless |= key == "rootless",
                _ => self.unreadable.push(line.to_owned()),
            }
            return;
        }
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .from_reader(line.as_bytes());
        for record in reader.records().flatten() {
            for field in &record {
                match field.split_once('=') {
                    Some(("image", value)) => self.images.push(value.trim().to_owned()),
                    Some(("rootless", _)) => self.rootless = true,
                    _ => {}
                }
            }
        }
    }
}
