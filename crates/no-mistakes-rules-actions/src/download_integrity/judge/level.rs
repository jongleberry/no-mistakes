//! One script: its own commands, and in between them the scripts nested in it.

use super::super::assign::{prepare_max_script, Bindings};
use super::super::env::UrlBindings;
use super::super::url::{self, dynamic};
use super::super::verify;
use super::super::words;
use super::partial::Partial;
use super::{command, operands, options, Hit, Scope, SkipAnnotationScope, StepEnv, Walk};
use std::cell::OnceCell;

impl Walk<'_> {
    pub(super) fn script(&mut self, script: &str, scope: Scope<'_, '_>) {
        let collect_skips = self.skip_scope == Some(SkipAnnotationScope::Line);
        let dialect = self.dialect;
        let mut raw = words::parse_step(script, dialect, self.strict, collect_skips);
        if !self.strict && raw.commands.iter().any(verify::command_verifies) {
            self.exempt = true;
            return;
        }
        let bindings = (!self.low).then(|| Bindings::collect(script, &raw));
        let expanded = bindings
            .as_ref()
            .and_then(|bindings| prepare_max_script(script, bindings, &raw.heredoc_ranges));
        // Under an enclosing level, any write of this script's can hide a name.
        let own = bindings
            .as_ref()
            .filter(|own| own.has_partial_urls() || scope.partial.is_some() && !own.is_empty())
            .map(|bindings| Partial {
                bindings,
                line_offset: scope.line_offset,
                outer: scope.partial,
            });
        // A skip comment covers only this script and the ones nested in it.
        let skipped = std::mem::take(&mut raw.skip_lines);
        let first_hit = self.hits.len();
        let env = match scope.env {
            StepEnv::Step(values) => values
                .filter(|values| !self.low && !values.is_empty())
                .and_then(|values| UrlBindings::new(values, script, &raw)),
            StepEnv::Nested(parent) => parent.and_then(|parent| parent.nested(script, &raw)),
        };
        let (mut parsed, original) = match &expanded {
            Some(expanded) => (
                words::parse_step(&expanded.text, dialect, self.strict, false),
                Some(raw),
            ),
            None => (raw, None),
        };
        if parsed.unterminated_heredoc {
            return;
        }
        let mut substitutions = std::mem::take(&mut parsed.substitutions);
        substitutions.sort_by_key(|(_, start, _)| *start);
        let processes = std::mem::take(&mut parsed.process_substitutions);
        let mut substitutions = substitutions.into_iter().peekable();
        let inner = Scope {
            partial: own.as_ref().or(scope.partial),
            env: StepEnv::Nested(env.as_ref()),
            ..scope
        };
        let binding = OnceCell::new();
        let mut commands = parsed.commands.into_iter().peekable();
        let mut redirected_until = 0;
        while let Some(mut command) = commands.next() {
            if super::curl::redirects_shell(&command) {
                // An inherited redirect outlives any redirect in a child shell.
                redirected_until = redirected_until.max(command.shell_end.unwrap_or(usize::MAX));
            }
            // The shell runs a command's substitutions before the command.
            let next = commands.peek().map(|next| next.anchor);
            // A check reads what its substitutions print, so a list downloaded
            // there does not close the window the check covers.
            let window = self.pending_start;
            while let Some(found) =
                substitutions.next_if(|(_, start, _)| next.is_none_or(|next| *start < next))
            {
                self.substitution(found, &processes, inner);
            }
            let raw_command = expanded
                .as_ref()
                .and_then(|expanded| expanded.original_anchor(command.anchor))
                .zip(original.as_ref())
                .and_then(|(anchor, raw)| command::at_anchor(raw, anchor));
            let original_command = if expanded.is_some() {
                raw_command
            } else {
                Some(&command)
            };
            if self.strict
                && original_command.is_some_and(verify::command_verifies)
                && verify::command_verifies(&command)
            {
                self.clear_from(window);
                continue;
            }
            self.shell_script(&command, inner);
            let Some((name, arg_at, indirect_command)) =
                command::downloader(&mut command, script, self.helpers, self.low, &binding)
            else {
                continue;
            };
            let args = command.words.get(arg_at + 1..).unwrap_or(&[]);
            let mut candidates = operands::url_words(&name, args);
            let unknown = self
                .low
                .then(|| options::unproven_argument(&name, args, &candidates, indirect_command))
                .flatten();
            if let Some((word, url)) = unknown {
                self.open_window();
                self.hits.push(Hit {
                    url: url.to_string(),
                    line: word.line + scope.line_offset,
                    command: name,
                    unanalyzable: true,
                    indirect_command,
                    too_deep: false,
                    dropped: false,
                });
                continue;
            }
            if name == "curl" {
                super::curl::exclude_sends(
                    &command,
                    args,
                    scope.depth,
                    command.anchor < redirected_until,
                    &mut candidates,
                );
            }
            let env = env.as_ref().and_then(|bindings| {
                let original = if expanded.is_some() {
                    raw_command?
                } else {
                    &command
                };
                let shape = operands::original_shape(original)?;
                shape
                    .matches(&name, arg_at, args.len())
                    .then_some((bindings, shape))
            });
            let mut unknown_role = (env.is_some() || inner.partial.is_some())
                && options::dynamic_option(&name, args).is_some();
            self.listed_downloads(&name, args, indirect_command, scope.line_offset);
            for operand in candidates {
                let word = operand.word;
                if indirect_command {
                    continue;
                }
                let line = word.line + scope.line_offset;
                let partial_url = inner
                    .partial
                    .filter(|_| !unknown_role)
                    .and_then(|partial| partial.resolve(word, operand.text, line));
                let url = partial_url
                    .as_deref()
                    .or_else(|| {
                        env.as_ref()
                            .filter(|(_, shape)| !unknown_role && shape.same_operand(&operand))
                            .and_then(|(env, _)| env.resolve(word, operand.text))
                    })
                    .unwrap_or(operand.text);
                unknown_role |= operand.may_be_option && dynamic(url);
                let Some(parsed) = url::http_url(url) else {
                    if self.strict && dynamic(url) {
                        self.open_window();
                    }
                    continue;
                };
                if parsed.checksum {
                    continue;
                }
                self.open_window();
                self.hits.push(Hit {
                    url: url.to_string(),
                    line,
                    command: name.clone(),
                    unanalyzable: false,
                    indirect_command: false,
                    too_deep: false,
                    dropped: false,
                });
            }
        }
        for found in substitutions {
            self.substitution(found, &processes, inner);
        }
        for hit in self.hits.iter_mut().skip(first_hit) {
            hit.dropped |= skipped.contains(&(hit.line - scope.line_offset));
        }
    }

    /// A download starts here: a later check clears only from this point.
    pub(super) fn open_window(&mut self) {
        if self.strict {
            self.pending_start = self.hits.len();
        }
    }
}
