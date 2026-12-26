use crate::config::Config;

pub fn show(_config: Config) {
    println!("{}", tally::config::cap());
}
