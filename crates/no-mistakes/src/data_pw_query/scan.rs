// Included into `data_pw_query` via `include!`; shares that module's imports.
// File discovery and per-file selector-attribute scanning.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileKind {
    Source,
    Test,
}

fn explicit_roots(root: &Path, scan: &[String]) -> Result<Vec<String>> {
    let paths: Vec<_> = scan.iter().map(|raw| PathBuf::from(raw.trim())).collect();
    crate::playwright::validate_files(root, &paths)?;
    Ok(crate::cli::with_root_relative_spellings(root, scan))
}

/// Inputs shared across every per-file scan in a run.
struct ScanConfig<'a> {
    value: &'a str,
    regex: &'a regex::Regex,
    roots: &'a [String],
    test_globs: &'a GlobSet,
    test_exclude_globs: &'a GlobSet,
    /// `None` when `selectorInclude` is unset (no extra source restriction).
    selector_include_globs: Option<&'a GlobSet>,
    exclude_globs: &'a GlobSet,
}

type ScanOutput = (
    Vec<(FileKind, DataPwHit)>,
    Vec<no_mistakes_ts_facts::unread::IncompleteFile>,
);

fn scan_files(
    files: &[PathBuf],
    root: &Path,
    scan: &ScanConfig<'_>,
    include: &DataPwInclude,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Result<ScanOutput> {
    scan_files_with_timeout_check(
        files,
        root,
        scan,
        include,
        session,
        &crate::invocation::check_timeout,
    )
}

fn scan_files_with_timeout_check(
    files: &[PathBuf],
    root: &Path,
    scan: &ScanConfig<'_>,
    include: &DataPwInclude,
    session: &crate::codebase::analysis_session::AnalysisSession,
    check_timeout: &(impl Fn() -> Result<()> + Sync),
) -> Result<ScanOutput> {
    files
        .par_iter()
        .try_fold(
            || (Vec::new(), Vec::new()),
            |(mut hits, mut incomplete), path| -> Result<_> {
                check_timeout()?;
                let rel = relative_slash_path(root, path);
                let (file_hits, file_incomplete) =
                    scan_file(path, &rel, scan, include, session, check_timeout)?;
                hits.extend(file_hits);
                incomplete.extend(file_incomplete);
                Ok((hits, incomplete))
            },
        )
        .try_reduce(
            || (Vec::new(), Vec::new()),
            |(mut lh, mut li), (mut rh, mut ri)| -> Result<_> {
                lh.append(&mut rh);
                li.append(&mut ri);
                Ok((lh, li))
            },
        )
}

type FileScanOutput = (
    Vec<(FileKind, DataPwHit)>,
    Option<no_mistakes_ts_facts::unread::IncompleteFile>,
);

fn scan_file(
    path: &Path,
    rel: &str,
    scan: &ScanConfig,
    include: &DataPwInclude,
    session: &crate::codebase::analysis_session::AnalysisSession,
    check_timeout: &(impl Fn() -> Result<()> + Sync),
) -> Result<FileScanOutput> {
    check_timeout()?;
    let matches_test = scan.test_globs.is_match(rel);
    if matches_test {
        if !include.test || scan.test_exclude_globs.is_match(rel) {
            return Ok((Vec::new(), None));
        }
    } else {
        let in_root =
            scan.roots.is_empty() || scan.roots.iter().any(|root| path_in_root(rel, root));
        let included = scan
            .selector_include_globs
            .is_none_or(|globs| globs.is_match(rel));
        if !include.source || !in_root || !included || scan.exclude_globs.is_match(rel) {
            return Ok((Vec::new(), None));
        }
    }
    let kind = if matches_test {
        FileKind::Test
    } else {
        FileKind::Source
    };
    let source = match session.read_source(path) {
        Ok(source) => source,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((Vec::new(), None))
        }
        Err(error) => {
            let unread =
                no_mistakes_ts_facts::unread::Unread::source(error.to_string()).at(rel.to_string());
            return Ok((Vec::new(), Some(unread)));
        }
    };
    let mut hits = Vec::new();
    // Check on the first scanned line, then periodically while traversing a
    // large file so one worker cannot monopolize the deadline past expiration.
    let mut work_since_timeout_check = u8::MAX;
    for (index, line) in source.lines().enumerate() {
        check_scan_timeout(&mut work_since_timeout_check, check_timeout)?;
        for caps in scan.regex.captures_iter(line) {
            check_scan_timeout(&mut work_since_timeout_check, check_timeout)?;
            let attribute = &caps["attr"];
            let matched = caps
                .name("dq")
                .or_else(|| caps.name("sq"))
                .map(|m| m.as_str())
                .unwrap_or("");
            if matched == scan.value {
                hits.push((
                    kind,
                    DataPwHit {
                        file: rel.to_string(),
                        line: index + 1,
                        attribute: attribute.to_string(),
                    },
                ));
            }
        }
    }
    Ok((hits, None))
}

fn check_scan_timeout(
    work_since_timeout_check: &mut u8,
    check_timeout: &(impl Fn() -> Result<()> + Sync),
) -> Result<()> {
    *work_since_timeout_check = work_since_timeout_check.wrapping_add(1);
    if *work_since_timeout_check == 0 {
        check_timeout()?;
    }
    Ok(())
}

/// Whether `rel` lives under directory prefix `root` (e.g. `app` matches
/// `app/page.tsx` but not `apply.ts`).
fn path_in_root(rel: &str, root: &str) -> bool {
    rel == root || (rel.starts_with(root) && rel.as_bytes().get(root.len()) == Some(&b'/'))
}
