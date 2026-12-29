use super::model::{JsonScalar, WorkflowCallEdge, WorkflowCallInputType, WorkflowNode};
use crate::ci_workflows::{secret_facts::Document, ParsedWorkflowDocument};
use std::cell::OnceCell;
use std::collections::HashMap;

struct Caller<'a> {
    source: &'a str,
    markers: OnceCell<Option<Document>>,
}

/// The parsed number alone cannot distinguish a version like 3.10 from 3.1.
/// Locate authored scalars only for callers that actually convert to strings.
pub(super) struct Literals<'a>(HashMap<&'a str, Caller<'a>>);

impl<'a> Literals<'a> {
    pub(super) fn new(documents: &'a [ParsedWorkflowDocument]) -> Self {
        Self(
            documents
                .iter()
                .filter_map(|doc| {
                    let source = doc.source.as_deref()?;
                    Some((
                        doc.path.as_str(),
                        Caller {
                            source,
                            markers: OnceCell::new(),
                        },
                    ))
                })
                .collect(),
        )
    }

    fn spelling(&self, from: &str, key: &str) -> Option<&str> {
        let (path, job) = from.rsplit_once('#')?;
        let caller = self.0.get(path)?;
        let document = caller
            .markers
            .get_or_init(|| Document::parse(caller.source))
            .as_ref()?;
        document.scalar_at(&["jobs", job, "with", key])
    }

    fn changed(
        &self,
        edge: &WorkflowCallEdge,
        callee: &WorkflowNode,
        key: &str,
        received: String,
    ) -> Option<String> {
        let authored = self.spelling(&edge.from, key)?;
        (authored != received).then(|| format!(
            "{} provides input {key} as {authored}, but {} receives {received:?}. Quote the literal to preserve its spelling",
            edge.from, callee.path
        ))
    }

    pub(super) fn mismatch(
        &self,
        edge: &WorkflowCallEdge,
        callee: &WorkflowNode,
        key: &str,
        value: &JsonScalar,
        declared: Option<WorkflowCallInputType>,
    ) -> Option<String> {
        use WorkflowCallInputType::{Boolean, Number, String};
        let declared = declared?;
        let actual = match (value, declared) {
            (JsonScalar::Text(text), _) if text.contains("${{") => return None,
            (JsonScalar::Text(_), String)
            | (JsonScalar::Number(_), Number)
            | (JsonScalar::Bool(_), Boolean) => return None,
            (JsonScalar::Bool(flag), String) => {
                return self.changed(edge, callee, key, flag.to_string())
            }
            (JsonScalar::Number(number), String) => {
                return self.changed(edge, callee, key, runner_number(number.as_f64()?)?)
            }
            (JsonScalar::Text(_), _) => "string",
            (JsonScalar::Number(_), _) => "number",
            (JsonScalar::Bool(_), _) => "boolean",
        };
        Some(format!(
            "{} provides input {key} as {actual}, but {} declares {}",
            edge.from,
            callee.path,
            declared.as_str()
        ))
    }
}

// actions/runner's WorkflowParser NumberToken.ToString uses invariant G15.
// Round first because rounding can move the exponent across a format boundary.
fn runner_number(number: f64) -> Option<String> {
    let scientific = format!("{number:.14E}");
    let (mantissa, exponent) = scientific.split_once('E')?;
    let exponent = exponent.parse::<i32>().ok()?;
    let trim = |s: &str| s.trim_end_matches('0').trim_end_matches('.').to_owned();
    if !(-4..15).contains(&exponent) {
        return Some(format!("{}E{exponent:+03}", trim(mantissa)));
    }
    let precision = (14 - exponent) as usize;
    let fixed = format!("{number:.precision$}");
    Some(if precision == 0 { fixed } else { trim(&fixed) })
}
