use super::{NavFrame, NavPass, NavValue};
use crate::test_flow::evaluate::policy::{TemplateMatch, TemplateSegment};
use crate::test_flow::TemplatePart;
use std::sync::Arc;

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn check_goto_target(
        &mut self,
        arg: Option<&NavValue<'a>>,
        line: u32,
        helper: Option<&Arc<str>>,
    ) {
        let readable = match arg {
            Some(NavValue::Text(target)) => {
                if let Some(pattern) = self.policy.match_exact(target) {
                    let found = (
                        line,
                        target.to_string(),
                        pattern.to_string(),
                        helper.cloned(),
                    );
                    self.disallowed_targets.push(found);
                }
                true
            }
            Some(NavValue::Template(segments)) => match self.policy.match_template(segments) {
                TemplateMatch::Disallowed(pattern) => {
                    self.disallowed_targets.push((
                        line,
                        format_template(segments),
                        pattern.to_string(),
                        helper.cloned(),
                    ));
                    true
                }
                TemplateMatch::Clean => true,
                TemplateMatch::Incomplete => false,
            },
            _ => false,
        };
        if !readable {
            let reason = "could not read the Playwright navigation target";
            self.incomplete
                .get_or_insert((line, reason, helper.cloned()));
        }
    }
}

impl<'a> NavFrame<'a> {
    pub(super) fn eval_template(&self, parts: &[TemplatePart]) -> NavValue<'a> {
        let mut segments: Vec<TemplateSegment> = Vec::new();
        for part in parts {
            match part {
                TemplatePart::Text(text) => push_known(&mut segments, text),
                TemplatePart::Substitution(binding) => {
                    match binding.and_then(|id| self.bindings.get(&id)) {
                        Some(NavValue::Text(text)) => push_known(&mut segments, text),
                        Some(NavValue::Template(inner)) => {
                            for seg in inner {
                                match seg {
                                    TemplateSegment::Known(text) => push_known(&mut segments, text),
                                    TemplateSegment::Unknown => {
                                        segments.push(TemplateSegment::Unknown);
                                    }
                                }
                            }
                        }
                        _ => segments.push(TemplateSegment::Unknown),
                    }
                }
            }
        }
        if segments
            .iter()
            .all(|s| matches!(s, TemplateSegment::Known(_)))
        {
            let mut full = String::new();
            for seg in segments {
                if let TemplateSegment::Known(text) = seg {
                    full.push_str(&text);
                }
            }
            return NavValue::Text(Arc::from(full));
        }
        NavValue::Template(segments)
    }
}

fn push_known(segments: &mut Vec<TemplateSegment>, text: &Arc<str>) {
    if let Some(TemplateSegment::Known(prev)) = segments.last_mut() {
        let mut merged = String::with_capacity(prev.len() + text.len());
        merged.push_str(prev);
        merged.push_str(text);
        *prev = Arc::from(merged);
    } else {
        segments.push(TemplateSegment::Known(text.clone()));
    }
}

pub(super) fn format_template(segments: &[TemplateSegment]) -> String {
    let mut out = String::new();
    for seg in segments {
        match seg {
            TemplateSegment::Known(text) => out.push_str(text),
            TemplateSegment::Unknown => out.push_str("${...}"),
        }
    }
    out
}
