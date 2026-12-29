use super::types::{
    ExportBucket, ExportOccurrence, ExportOrigin, PreparedUniqueExportFinding, UniqueExportFinding,
    UniqueExportsOptions,
};
use super::RULE_ID;
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn unique_export_findings(
    occurrences: Vec<ExportOccurrence>,
    options: UniqueExportsOptions,
) -> Result<Vec<PreparedUniqueExportFinding>> {
    let mut buckets: BTreeMap<(String, ExportBucket), Vec<ExportOccurrence>> = BTreeMap::new();
    for occurrence in occurrences {
        buckets
            .entry((
                occurrence.name.clone(),
                occurrence
                    .bucket
                    .key(options.unique_across_types_and_values),
            ))
            .or_default()
            .push(occurrence);
    }

    let mut findings = Vec::new();
    for ((name, bucket), occurrences) in buckets {
        let (unique_occurrences, folded) = fold_by_origin(occurrences);
        if unique_occurrences.len() < 2 {
            continue;
        }
        let active_occurrences = unique_occurrences
            .iter()
            .filter(|occurrence| !suppressed(occurrence))
            .collect::<Vec<_>>();
        // Baseline and audit reports must select their public duplicate from
        // the same active occurrences. Suppressed occurrences below are only
        // sidecars for directive accounting.
        let first_active = active_occurrences.first().copied();
        if let Some(first_active) = first_active {
            for duplicate in active_occurrences.into_iter().skip(1) {
                findings.push(finding(duplicate, first_active, &name, bucket, None));
            }
        }

        // Retain every suppressed duplicate as an accounting sidecar without
        // permitting it to become the public comparison anchor. The anchor's
        // definition needs no comment, so all of its comments stay unused.
        let sidecar_anchor = first_active.or_else(|| unique_occurrences.first());
        if let Some(sidecar_anchor) = sidecar_anchor {
            for suppressed in unique_occurrences
                .iter()
                .chain(&folded)
                .filter(|occurrence| suppressed(occurrence))
            {
                if suppressed.origin != sidecar_anchor.origin {
                    findings.push(finding(
                        suppressed,
                        sidecar_anchor,
                        &name,
                        bucket,
                        suppressed.suppression_location.clone(),
                    ));
                }
            }
        }
    }
    findings.sort();
    findings.dedup();
    Ok(findings)
}

fn runtime_sibling(file: &str) -> Option<String> {
    [(".d.ts", ".js"), (".d.cts", ".cjs"), (".d.mts", ".mjs")]
        .into_iter()
        .find_map(|(suffix, extension)| {
            file.strip_suffix(suffix)
                .map(|stem| format!("{stem}{extension}"))
        })
}

// Within one public name and bucket, either end of a declaration re-export
// can have a runtime sibling. Always fold the resolved declaration origin so
// its own occurrence and every barrel that publishes it stay together.
fn pair_declarations(occurrences: &mut [ExportOccurrence]) {
    let mut runtime = BTreeMap::new();
    for occurrence in occurrences.iter() {
        let origin = &occurrence.origin;
        let declaration = || (origin.file.clone(), origin.name.clone());
        if let Some(sibling) = runtime_sibling(&occurrence.file) {
            runtime.insert(sibling, declaration());
        }
        // Only a name-preserving re-export can supply a fallback. The sibling
        // that publishes the name takes precedence regardless of file order.
        if origin.file != occurrence.file && origin.name == occurrence.name {
            if let Some(sibling) = runtime_sibling(&origin.file) {
                runtime.entry(sibling).or_insert_with(declaration);
            }
        }
    }
    if runtime.is_empty() {
        return;
    }
    let mut origins = BTreeMap::new();
    for occurrence in occurrences.iter() {
        if let Some((file, name)) = runtime.get(&occurrence.file) {
            origins.insert((file, name), occurrence.origin.clone());
        }
    }
    for occurrence in occurrences {
        let declaration = (&occurrence.origin.file, &occurrence.origin.name);
        if let Some(origin) = origins.get(&declaration) {
            (occurrence.origin.file, occurrence.origin.name) =
                (origin.file.clone(), origin.name.clone());
        }
    }
}

/// One occurrence for each definition, and the suppressed ones that it stands for. Each
/// of those needs its own comment: without it, that occurrence would be the reported one.
/// A suppressed occurrence behind an unsuppressed kept one is dropped instead: nothing
/// would be reported without its comment either, so the comment stays unused.
fn fold_by_origin(
    mut occurrences: Vec<ExportOccurrence>,
) -> (Vec<ExportOccurrence>, Vec<ExportOccurrence>) {
    occurrences.sort_by(|a, b| (&a.file, a.line, &a.kind).cmp(&(&b.file, b.line, &b.kind)));
    pair_declarations(&mut occurrences);
    let declared: BTreeSet<ExportOrigin> = occurrences
        .iter()
        .filter(|occurrence| is_declaration(occurrence))
        .map(|occurrence| occurrence.origin.clone())
        .collect();
    let mut kept: Vec<ExportOccurrence> = Vec::new();
    let mut folded: Vec<ExportOccurrence> = Vec::new();
    let mut origin_indices: BTreeMap<ExportOrigin, usize> = BTreeMap::new();
    for occurrence in occurrences {
        let Some(&index) = origin_indices.get(&occurrence.origin) else {
            origin_indices.insert(occurrence.origin.clone(), kept.len());
            kept.push(occurrence);
            continue;
        };
        let replaced = suppressed(&kept[index]) && !suppressed(&occurrence);
        let dropped = if replaced {
            std::mem::replace(&mut kept[index], occurrence)
        } else {
            occurrence
        };
        // A comment at the declaration also covers its re-exports.
        let covered = !is_declaration(&dropped) && declared.contains(&dropped.origin);
        // The replacement's own comment decided which occurrence is visible. Any
        // other occurrence's comment matters only when the kept one is suppressed
        // too: without it the occurrence would replace the kept one.
        let matters = replaced || suppressed(&kept[index]);
        if suppressed(&dropped) && !covered && matters {
            folded.push(dropped);
        }
    }
    (kept, folded)
}

fn is_declaration(occurrence: &ExportOccurrence) -> bool {
    occurrence.file == occurrence.origin.file
}

fn finding(
    duplicate: &ExportOccurrence,
    first: &ExportOccurrence,
    name: &str,
    bucket: ExportBucket,
    suppression_source_location: Option<(String, u32)>,
) -> PreparedUniqueExportFinding {
    PreparedUniqueExportFinding {
        finding: UniqueExportFinding {
            rule: RULE_ID.to_string(),
            file: duplicate.file.clone(),
            line: duplicate.line,
            export_name: name.to_string(),
            export_kind: bucket.as_str().to_string(),
            message: format!(
                "{} `{}` is already exported from {}:{}; rename or consolidate this exported API",
                bucket.message_label(),
                name,
                first.file,
                first.line
            ),
        },
        suppression_source_location,
    }
}

fn suppressed(occurrence: &ExportOccurrence) -> bool {
    // Re-export provenance can be populated independently from the legacy
    // boolean while deferred aggregate suppression is resolving a source
    // directive. Either representation means this occurrence is a sidecar.
    occurrence.suppressed || occurrence.suppression_location.is_some()
}
