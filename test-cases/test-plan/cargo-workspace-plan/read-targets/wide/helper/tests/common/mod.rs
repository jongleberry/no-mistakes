pub fn load(name: &str) -> usize {
    let output = std::process::Command::new("cat").arg(name).output();
    output.unwrap().stdout.len()
}
