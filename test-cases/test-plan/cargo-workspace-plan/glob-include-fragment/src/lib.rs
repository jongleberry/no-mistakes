#[cfg(test)]
mod tests {
    enum Switch {
        On,
    }

    use Switch::*;
    include!("fragment.rs");
}
