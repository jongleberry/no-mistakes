#[derive(Debug, Default, Clone, Copy)]
pub struct CheckFactStats {
    pub files_discovered: usize,
    pub files_parsed: usize,
    pub parse_errors: usize,
}

pub fn unproven_member_query_warning(count: u32) -> Option<String> {
    (count > 0).then(|| {
        format!(
            "warning: {count} SQL-looking member .query calls lack executor proof (use --format json to list sites)"
        )
    })
}
