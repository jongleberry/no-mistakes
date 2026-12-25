pub mod report;

// Neither module holds a test. Their attributes cannot make one.
#[cfg(test)]
mod linted;
#[cfg(test)]
mod skipped;

// An attribute here makes a test on some platforms.
#[cfg(test)]
mod platform;
