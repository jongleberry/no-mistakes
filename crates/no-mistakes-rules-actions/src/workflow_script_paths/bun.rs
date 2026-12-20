/// First explicit input of a Bun test, lint, fmt or build invocation.
/// Abstain when an option could consume the following path.
pub fn bun_input<'a>(args: impl Iterator<Item = &'a str>) -> Option<usize> {
    let mut args = args.enumerate();
    while let Some((index, arg)) = args.next() {
        match arg {
            "--" => return args.next().map(|(offset, _)| offset),
            "--config"
            | "-c"
            | "--env-file"
            | "--target"
            | "--outdir"
            | "--outfile"
            | "--preload"
            | "--timeout"
            | "--retry"
            | "--test-name-pattern"
            | "-t" => {
                args.next()?;
            }
            "--coverage" | "--check" | "--write" | "--fix" | "--minify" | "--watch" => {}
            flag if flag.starts_with("--") && flag.contains('=') => {}
            flag if flag.starts_with('-') => return None,
            _ => return Some(index),
        }
    }
    None
}
