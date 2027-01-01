use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reach {
    pub path: Vec<String>,
    pub cross_file_hops: usize,
    pub transaction: bool,
}
pub fn prefer_nontransaction(left: Reach, right: Reach) -> Reach {
    if (
        left.transaction,
        left.path.len(),
        left.cross_file_hops,
        &left.path,
    ) <= (
        right.transaction,
        right.path.len(),
        right.cross_file_hops,
        &right.path,
    ) {
        left
    } else {
        right
    }
}
pub fn shortest(values: impl Iterator<Item = Reach>) -> Option<Reach> {
    values.min_by(|l, r| {
        (l.path.len(), l.cross_file_hops, &l.path, l.transaction).cmp(&(
            r.path.len(),
            r.cross_file_hops,
            &r.path,
            r.transaction,
        ))
    })
}

pub struct SiteFinding<'a> {
    pub file: String,
    pub line: u32,
    pub offset: u32,
    pub construct: &'a str,
    pub callee: &'a str,
    pub kind: &'a str,
    pub caller: Option<&'a str>,
    pub base_message: &'a str,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct Pending {
    caller: u32,
    pub finding: RuleFinding,
    pub invocation: Option<u32>,
    pub downstream: Option<(String, usize)>,
}

impl Pending {
    pub fn new(caller: u32, finding: RuleFinding) -> Self {
        Self {
            caller,
            finding,
            invocation: None,
            downstream: None,
        }
    }
}

pub fn build_finding(meta: SiteFinding<'_>, reach: &Reach) -> Pending {
    let mut path = reach.path.clone();
    if let Some(caller) = meta.caller {
        path.insert(0, caller.to_string());
    }
    let path = path.join(" → ");
    let transaction = if reach.transaction {
        " (transaction client only; merge statements instead of parallelizing)"
    } else {
        ""
    };
    Pending::new(
        meta.offset,
        RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: super::super::RULE_ID.to_string(),
            file: meta.file,
            line: meta.line as usize,
            message: format!(
                "{}: {} `{}` reaches `{}` via {path}{transaction}",
                meta.base_message, meta.construct, meta.callee, meta.kind
            ),
            import: Some(meta.callee.to_string()),
            target: Some(format!("{}: {path}", meta.kind)),
        },
    )
}

/// Keep repeated physical calls on the same line distinct while deduplicating
/// an occurrence selected by overlapping rule applications.
pub fn label_findings(findings: &mut Vec<Pending>) {
    findings.sort();
    findings.dedup();
    let mut totals = BTreeMap::new();
    for item in findings.iter() {
        *totals.entry(item.finding.clone()).or_insert(0usize) += 1;
    }
    let mut seen = BTreeMap::new();
    for item in findings {
        let finding = &mut item.finding;
        if totals.get(finding).copied().unwrap_or_default() > 1 {
            let occurrence = seen.entry(finding.clone()).or_insert(0usize);
            *occurrence += 1;
            finding.message = format!("{} (occurrence {})", finding.message, occurrence);
        }
    }
}
