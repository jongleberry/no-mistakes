use super::{NavFrame, NavValue};
use crate::test_flow::evaluate::policy::TemplateSegment;
use crate::test_flow::TemplatePart;
use std::sync::Arc;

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
