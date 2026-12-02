use super::super::fragment_ast::FragmentStar;
use super::super::fragment_parse::{self, FragmentContext, StarKey};
use crate::codebase::postgres::embedded::{CallSqlFragment, CallSqlFragmentAssembly};
use crate::fx::FxHashMap;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Token;
use std::cell::RefCell;

pub(super) enum Keep {
    Report,
    Advise,
    Skip,
}

/// The pieces of one assembled statement read together. A piece alone cannot
/// see the alias that consumes its star or the CTE that a later piece names.
pub(super) struct JoinedPieces {
    starts: Vec<usize>,
    survivors: RefCell<FxHashMap<StarKey, usize>>,
    narrowing_assumed: bool,
    context: FragmentContext,
    own_ctes: Vec<Vec<String>>,
    depths: Vec<super::scope::PieceDepth>,
    texts: Vec<String>,
    first_opaque: Option<usize>,
}

impl JoinedPieces {
    pub(super) fn new(fragments: &[CallSqlFragment]) -> Self {
        Self::build(fragments, false)
    }

    /// The pieces one helper appends to a builder it receives as a parameter.
    /// The projection that opens the statement is in the caller, so it is
    /// assumed to be explicit columns and what it would narrow is advisory.
    pub(super) fn helper(fragments: &[CallSqlFragment]) -> Self {
        Self::build(fragments, true)
    }

    fn build(fragments: &[CallSqlFragment], unseen_head: bool) -> Self {
        let head = if unseen_head { helper_head(&fragments[0].sql) } else { "" };
        let mut text = String::from(head);
        let starts = piece_start_lines(fragments);
        for fragment in fragments {
            text.push_str(&fragment.sql);
            text.push('\n');
        }
        let mut narrowing = super::opaque::narrowing(fragments, &text, head, unseen_head);
        if unseen_head && narrowing.unparsed {
            narrowing.stars = super::piece_narrowing::narrowed_alone(fragments, &starts);
        }
        Self {
            starts,
            survivors: RefCell::new(narrowing.stars),
            narrowing_assumed: narrowing.assumed,
            context: fragment_parse::parse_context(&text),
            own_ctes: fragments
                .iter()
                .map(|fragment| fragment_parse::parse_context(&fragment.sql).ctes)
                .collect(),
            depths: fragments
                .iter()
                .map(|fragment| {
                    if fragment.assembly == CallSqlFragmentAssembly::Opaque
                        || fragment_parse::has_raw_hole(&fragment.sql)
                    {
                        super::scope::PieceDepth::unknown()
                    } else {
                        super::scope::PieceDepth::of(&fragment.sql)
                    }
                })
                .collect(),
            texts: fragments
                .iter()
                .map(|fragment| fragment.sql.clone())
                .collect(),
            first_opaque: fragments
                .iter()
                .position(|fragment| fragment.assembly == CallSqlFragmentAssembly::Opaque),
        }
    }

    pub(super) fn capped_helper(fragments: &[CallSqlFragment]) -> Self {
        let starts = piece_start_lines(fragments);
        let stars = super::piece_narrowing::narrowed_alone(fragments, &starts);
        Self {
            starts,
            survivors: RefCell::new(stars),
            narrowing_assumed: true,
            ..Self::standalone()
        }
    }

    pub(super) fn standalone() -> Self {
        Self {
            starts: vec![1],
            survivors: RefCell::default(),
            narrowing_assumed: false,
            context: FragmentContext::default(),
            own_ctes: Vec::new(),
            depths: Vec::new(),
            texts: Vec::new(),
            first_opaque: None,
        }
    }

    pub(super) fn has_opaque_before(&self, index: usize) -> bool {
        self.first_opaque.is_some_and(|at| at < index)
    }

    /// Whether `star` survives. For a key the joined statement narrows, only
    /// as many pieces' stars as the joined statement keeps are reported. The
    /// rest are skipped, or advisory when the narrowing rests on SQL the
    /// analyzer cannot see.
    pub(super) fn keeps(&self, index: usize, star: &FragmentStar) -> Keep {
        let start = self.starts.get(index).copied().unwrap_or(1);
        let mut key = fragment_parse::star_key(star);
        key.0 = start + star.line.max(1) - 1;
        match self.survivors.borrow_mut().get_mut(&key) {
            Some(left) if *left > 0 => {
                *left -= 1;
                Keep::Report
            }
            Some(_) if self.narrowing_assumed => Keep::Advise,
            Some(_) => Keep::Skip,
            None => Keep::Report,
        }
    }

    /// A CTE declared in an earlier piece. A CTE only scopes text after its
    /// `WITH`, so a later piece never hides a physical read, and a piece that
    /// declares the name itself is resolved by its own parse, where
    /// `WITH users AS (SELECT * FROM users)` still reads the physical table.
    pub(super) fn declares_cte(&self, index: usize, line: usize, name: &str) -> bool {
        let head = self.head_depth(index, line);
        self.own_ctes
            .iter()
            .take(index)
            .enumerate()
            .any(|(from, own)| {
                own.iter().any(|declared| declared == name)
                    && super::scope::cte_reaches(&self.depths, from, index, head)
            })
            && !self
                .own_ctes
                .get(index)
                .is_some_and(|own| own.iter().any(|declared| declared == name))
    }

    fn head_depth(&self, index: usize, line: usize) -> super::scope::PieceDepth {
        let text = self.texts.get(index).map_or("", String::as_str);
        let end = text
            .match_indices('\n')
            .nth(line.saturating_sub(1))
            .map_or(text.len(), |(at, _)| at);
        if fragment_parse::has_raw_hole(&text[..end]) {
            return super::scope::PieceDepth::unknown();
        }
        super::scope::PieceDepth::of(&text[..end])
    }

    /// `name`, the relation a star resolved to, is declared in the joined text.
    /// A qualifier that resolved to it through another name (`x.*` for
    /// `FROM users x`) reads the physical table, so it is not hidden.
    pub(super) fn declares_named(&self, star: &FragmentStar, name: &str) -> bool {
        star.qualifier.as_deref().is_none_or(|q| q == name) && self.declares(name)
    }

    pub(super) fn declares(&self, name: &str) -> bool {
        self.context
            .ctes
            .iter()
            .chain(&self.context.derived_aliases)
            .any(|declared| declared == name)
    }
}

fn piece_start_lines(fragments: &[CallSqlFragment]) -> Vec<usize> {
    fragments
        .iter()
        .scan(1, |line, fragment| {
            let start = *line;
            *line += fragment.sql.matches('\n').count() + 1;
            Some(start)
        })
        .collect()
}

pub(super) fn helper_head(sql: &str) -> &'static str {
    let tokens = fragment_parse::tokenize(sql);
    match fragment_parse::next_code(&tokens, 0).map(|(_, token)| &token.token) {
        Some(Token::Word(word)) => match word.keyword {
            Keyword::SELECT | Keyword::WITH | Keyword::VALUES => "",
            Keyword::JOIN | Keyword::INNER | Keyword::LEFT | Keyword::RIGHT | Keyword::FULL
            | Keyword::CROSS | Keyword::NATURAL => "SELECT 1 FROM (VALUES (1)) ",
            _ => "SELECT 1 ",
        },
        _ => "SELECT 1 ",
    }
}
