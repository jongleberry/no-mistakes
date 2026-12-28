/// Offsets retain the shell word's line and expansion metadata in the rule.
pub struct BunInput<'a> {
    pub index: usize,
    pub additional: Vec<usize>,
    /// An unknown build flag ends the provable prefix of entrypoints.
    pub unsupported: Option<usize>,
    pub cwd: Option<(usize, &'a str)>,
    pub run: bool,
}

/// Parse arguments following bun. An error identifies the unsupported option.
pub fn bun_input<'a>(args: impl Iterator<Item = &'a str>) -> Result<Option<BunInput<'a>>, usize> {
    let mut args = args.enumerate();
    let mut command = "";
    let mut cwd = None;
    let mut filtered = false;
    let mut unsupported = None;
    let mut entries = Vec::new();
    while let Some((index, arg)) = args.next() {
        let (flag, attached) = arg
            .split_once('=')
            .map_or((arg, None), |(key, value)| (key, Some(value)));
        let input = match flag {
            "--cwd" => {
                let value = attached
                    .map(|value| (index, value))
                    .or_else(|| args.next())
                    .ok_or(index)?;
                if value.1.is_empty() {
                    return Err(index);
                }
                cwd = Some(value);
                continue;
            }
            "--version" | "-v" | "--revision" | "--help" | "-h" => return Ok(None),
            "-e" | "--eval" if command != "build" => return Ok(None),
            "--" if command == "build" => {
                entries.extend(args.map(|(offset, _)| offset));
                break;
            }
            "--" => args.next().map(|(offset, _)| offset),
            _ if takes_value(command, flag) => {
                filtered |= flag == "--filter";
                if attached.is_none() {
                    args.next().ok_or(index)?;
                }
                continue;
            }
            _ if boolean(command, flag) => continue,
            _ if arg.starts_with('-') && !entries.is_empty() => {
                // Its next word might be an option value, not another entry.
                unsupported = Some(index);
                break;
            }
            _ if arg.starts_with('-') => return Err(index),
            _ if command.is_empty()
                && matches!(arg, "test" | "lint" | "fmt" | "build" | "run" | "x") =>
            {
                command = arg;
                continue;
            }
            _ if command == "build" => {
                entries.push(index);
                continue;
            }
            _ => Some(index),
        };
        return Ok(input.map(|index| BunInput {
            index,
            additional: Vec::new(),
            unsupported: None,
            cwd,
            // Filtered scripts belong to selected workspaces, not the nearest package.
            run: command == "run" && !filtered,
        }));
    }
    let mut inputs = entries.into_iter();
    Ok(inputs.next().map(|index| BunInput {
        index,
        additional: inputs.collect(),
        unsupported,
        cwd,
        run: false,
    }))
}

fn takes_value(command: &str, flag: &str) -> bool {
    matches!(
        flag,
        "--config" | "-c" | "--env-file" | "--preload" | "-r" | "--define" | "--loader"
    ) || match command {
        "test" => matches!(
            flag,
            "--timeout"
                | "--retry"
                | "--test-name-pattern"
                | "-t"
                | "--reporter"
                | "--coverage-dir"
                | "--coverage-reporter"
                | "--rerun-each"
        ),
        "build" => matches!(
            flag,
            "--target"
                | "--packages"
                | "--outdir"
                | "--outfile"
                | "--format"
                | "--external"
                | "--root"
                | "--public-path"
                | "-e"
                | "--entry-naming"
                | "--asset-naming"
                | "--chunk-naming"
                | "--banner"
                | "--footer"
                | "--conditions"
                | "--env"
        ),
        "" | "run" => matches!(flag, "--filter" | "--shell"),
        _ => false,
    }
}

fn boolean(command: &str, flag: &str) -> bool {
    matches!(
        flag,
        "--smol" | "--watch" | "--hot" | "--silent" | "--bun" | "--no-env-file"
    ) || match command {
        "test" => matches!(
            flag,
            "--coverage"
                | "--bail"
                | "--only"
                | "--todo"
                | "--concurrent"
                | "--randomize"
                | "--update-snapshots"
                | "-u"
                | "--pass-with-no-tests"
        ),
        "build" => matches!(
            flag,
            "--compile"
                | "--sourcemap"
                | "--minify"
                | "--minify-whitespace"
                | "--minify-syntax"
                | "--minify-identifiers"
                | "--keep-names"
                | "--metafile"
                | "--splitting"
                | "--production"
                | "--no-bundle"
        ),
        "lint" => matches!(flag, "--fix" | "--quiet" | "--deny-warnings"),
        "fmt" => matches!(flag, "--check" | "--write"),
        "run" => matches!(flag, "--if-present" | "--parallel" | "--sequential"),
        _ => false,
    }
}
