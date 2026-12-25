use crate::config::Config;

// `collect`, `sum` and `drain` are methods of the standard library here. The
// dependency's free functions and crate-private method cannot be what is called.
pub fn report(_config: Config, mut rows: Vec<u32>) -> u32 {
    let kept: Vec<u32> = rows.drain(..).collect();
    kept.into_iter().sum()
}
