//! Express each positive pattern in the same working directory before
//! intersecting fixed prefixes or applying working-directory-relative limits.
use super::PathOrigin;

#[derive(Default)]
pub(in super::super) struct Frame {
    cwd: Option<(Vec<u32>, Vec<String>)>,
}

impl Frame {
    pub(super) fn new(cwd: Option<&PathOrigin>) -> Self {
        Self {
            cwd: cwd
                .filter(|path| {
                    !path.temp_sites.is_empty() && !path.dynamic && !path.inexact_components
                })
                .map(|path| (path.temp_sites.clone(), path.segments.clone())),
        }
    }

    pub(in super::super) fn offset(&self, scan: &PathOrigin) -> Option<usize> {
        if let Some(length) = scan.glob_cwd_len {
            return (length <= scan.segments.len()).then_some(length);
        }
        let (id, parts) = self.cwd.as_ref()?;
        (scan.temp_sites == *id && scan.segments.starts_with(parts)).then_some(parts.len())
    }

    fn base<'a>(&self, scan: &'a PathOrigin) -> &'a [String] {
        let parts = &scan.segments[self.offset(scan).unwrap_or_default()..];
        let trailing = parts.last().is_some_and(|part| part == "**");
        let limit = parts.len().saturating_sub(if trailing { 2 } else { 1 });
        let fixed = parts[..limit]
            .iter()
            .take_while(|part| !part.contains(['*', '?']))
            .count();
        &parts[..fixed]
    }

    pub(super) fn common(&self, pattern: &PathOrigin) -> Vec<String> {
        let mut roots = pattern.atoms().iter().map(|scan| self.base(scan));
        let mut common = roots.next().unwrap_or_default();
        for other in roots {
            let length = common.iter().zip(other).take_while(|(a, b)| a == b).count();
            common = &common[..length];
        }
        common.to_vec()
    }
}
