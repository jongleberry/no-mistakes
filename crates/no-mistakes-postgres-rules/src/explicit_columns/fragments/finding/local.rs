use super::{FileScanner, FragmentContext, FragmentStar, JoinedPieces};
impl FileScanner<'_> {
    pub(in crate::explicit_columns::fragments) fn is_local_relation_alias(
        &self,
        star: &FragmentStar,
        ctx: &FragmentContext,
        pieces: &JoinedPieces,
        index: usize,
        relation: &str,
        is_physical_target: bool,
    ) -> bool {
        !is_physical_target
            && no_mistakes_postgres_sql::idents::relation_suffix_key(relation) == relation
            && (ctx.ctes.iter().any(|cte| cte == relation)
                || pieces.declares_cte(index, star.line, relation)
                || star.relation.is_none()
                    && (pieces.declares_named(star, relation)
                        || ctx.derived_aliases.iter().any(|a| a == relation)))
    }
}
