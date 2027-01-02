#[derive(Debug, Clone)]
pub enum FilesystemFacts {
    InvalidConfig(usize),
    Config {
        directory: String,
        base: String,
    },
    Handlers {
        kit: bool,
        handlers: Vec<(String, usize)>,
        star_reexport_lines: Vec<usize>,
    },
}
