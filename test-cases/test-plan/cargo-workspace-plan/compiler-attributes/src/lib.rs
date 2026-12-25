pub mod report;

// Neither module holds a test. The compiler defines their attributes.
#[cfg(test)]
mod exported;
#[cfg(test)]
mod samples;
