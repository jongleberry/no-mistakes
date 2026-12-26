pub enum Never {}

pub trait Marker {}

enum Local {
    Hidden,
}

trait LocalTrait {
    fn internal(&self);
}
