use super::super::fragment_parse;
use super::{CallSqlFragment, FileScanner, JoinedPieces};
use no_mistakes_postgres_engine::embedded::MAX_EMBEDDED_SQL_VARIANTS;
use no_mistakes_postgres_engine::fx::FxHashMap;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Token;

impl FileScanner<'_> {
    pub(super) fn scan_helper_appends<'a>(
        &mut self,
        fragments: impl Iterator<Item = &'a CallSqlFragment>,
    ) {
        for group in group_by_helper(fragments) {
            if group[0].append_owner.is_none() {
                self.scan_fragment(group[0], &JoinedPieces::standalone(), 0);
                continue;
            }
            if let Some(paths) = helper_paths(&group) {
                for path in paths {
                    self.scan_helper_path(path, JoinedPieces::helper);
                }
            } else {
                self.scan_helper_path(group, JoinedPieces::capped_helper);
            }
        }
    }

    fn scan_helper_path(
        &mut self,
        path: Vec<&CallSqlFragment>,
        assemble: fn(&[CallSqlFragment]) -> JoinedPieces,
    ) {
        let owned: Vec<_> = path.into_iter().cloned().collect();
        let pieces = assemble(&owned);
        for (index, fragment) in owned.iter().enumerate() {
            self.scan_fragment(fragment, &pieces, index);
        }
    }
}

fn group_by_helper<'a>(
    fragments: impl Iterator<Item = &'a CallSqlFragment>,
) -> Vec<Vec<&'a CallSqlFragment>> {
    let mut groups: Vec<Vec<&CallSqlFragment>> = Vec::new();
    let mut by_owner = FxHashMap::default();
    for fragment in fragments {
        if let Some(owner) = &fragment.append_owner {
            let at = *by_owner.entry(owner.id).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups[at].push(fragment);
        } else {
            groups.push(vec![fragment]);
        }
    }
    groups
}

fn helper_paths<'a>(group: &[&'a CallSqlFragment]) -> Option<Vec<Vec<&'a CallSqlFragment>>> {
    let mut pending = vec![(group.to_vec(), None)];
    let mut complete = Vec::new();
    while let Some((pieces, previous)) = pending.pop() {
        // Source offsets order nested choices after the arms that enclose them.
        let next = pieces
            .iter()
            .flat_map(|piece| branches(piece))
            .map(|&(id, _)| id)
            .filter(|id| previous.is_none_or(|previous| *id > previous))
            .min();
        let Some(id) = next else {
            complete.push(pieces);
            continue;
        };
        for arm in [false, true] {
            let path: Vec<_> = pieces
                .iter()
                .copied()
                .filter(|piece| !branches(piece).contains(&(id, !arm)))
                .collect();
            if !path.is_empty() {
                pending.push((path, Some(id)));
            }
        }
        if pending.len() + complete.len() > MAX_EMBEDDED_SQL_VARIANTS {
            return None;
        }
    }
    Some(complete)
}

pub(super) fn branches(fragment: &CallSqlFragment) -> &[(u32, bool)] {
    fragment
        .append_owner
        .as_ref()
        .map_or(&[], |owner| &owner.branches)
}

pub(super) fn helper_head(sql: &str) -> &'static str {
    let tokens = fragment_parse::tokenize(sql);
    match fragment_parse::next_code(&tokens, 0).map(|(_, token)| &token.token) {
        Some(Token::Word(word)) => match word.keyword {
            Keyword::SELECT | Keyword::WITH | Keyword::VALUES => "",
            Keyword::JOIN
            | Keyword::INNER
            | Keyword::LEFT
            | Keyword::RIGHT
            | Keyword::FULL
            | Keyword::CROSS
            | Keyword::NATURAL => "SELECT 1 FROM (VALUES (1)) ",
            _ => "SELECT 1 ",
        },
        _ => "SELECT 1 ",
    }
}
