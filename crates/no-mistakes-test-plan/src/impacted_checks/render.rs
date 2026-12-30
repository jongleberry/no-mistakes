use super::ImpactedChecksReport;
use anyhow::Result;
use no_mistakes_core::cli::Format;
use no_mistakes_impacted_checks::RenderFormat;

pub(super) fn render(report: &ImpactedChecksReport, format: Format) -> Result<String> {
    let format = match format {
        Format::Json => RenderFormat::Json,
        Format::Yml => RenderFormat::Yml,
        Format::Paths => RenderFormat::Paths,
        Format::Md => RenderFormat::Md,
        Format::Human => RenderFormat::Human,
    };
    no_mistakes_impacted_checks::render(report, format)
}
