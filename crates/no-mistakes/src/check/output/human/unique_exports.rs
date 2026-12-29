use super::diagnostic_line;
use no_mistakes::codebase::unique_exports::UniqueExportFinding;

pub(super) fn print(findings: &[UniqueExportFinding]) -> std::io::Result<()> {
    const SUFFIX: &str = "; rename or consolidate this exported API";
    let shared = findings.len() > 1 && findings.iter().all(|f| f.message.ends_with(SUFFIX));
    if shared {
        diagnostic_line!("unique-exports: rename or consolidate each duplicate export");
    }
    for f in findings {
        let message = if shared {
            f.message.strip_suffix(SUFFIX).unwrap_or(&f.message)
        } else {
            &f.message
        };
        diagnostic_line!(
            "{}[{}] {}:{} {message}",
            f.rule,
            f.export_name,
            f.file,
            f.line
        );
    }
    Ok(())
}
