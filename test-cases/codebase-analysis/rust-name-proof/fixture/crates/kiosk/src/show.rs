use crate::config::Config;

pub fn show(_config: Config) {
    println!("{}", dbg!(tally::config::cap()));
}
