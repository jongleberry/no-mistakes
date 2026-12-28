//! Consumes `echo`/`printf` pipeline stages feeding a shell or `xargs`.

use super::super::consumer::{
    consumer_key, feeds_shell, passes_input_through, pipeline_consumer, Consumer, XargsTarget,
};
use super::super::{env_writes, Place, Script, Text, Unread};
use super::display::stdout_is_just_printed;
use super::stage::{contains_printer, has_caller_expansion, stage_stdout, StageOutput};
use std::ops::Range;
use tree_sitter::Node;

pub(in crate::shell_commands) fn read_pipeline(
    source: &Text,
    root: Node<'_>,
    pipeline: Node<'_>,
    place: Place,
    used_ranges: &mut Vec<Range<usize>>,
    script: &mut Script,
) {
    let stages: Vec<_> = pipeline.named_children(&mut pipeline.walk()).collect();
    let mut unknown_tee_write = false;
    for (index, stage) in stages.iter().enumerate() {
        let later = &stages[index + 1..];
        let tee_write = env_writes::tee_write(source, later);
        let consumer = pipeline_consumer(source, later);
        if tee_write.is_none() && consumer.is_none() {
            continue;
        }
        let output = stage_stdout(source, *stage, place.depth, place.ifs_modified);
        if let Some(write) = tee_write.and_then(|kind| {
            tee_environment_write(source, *stage, &output, kind, unknown_tee_write)
        }) {
            unknown_tee_write |= write.unknown;
            used_ranges.push(stage.byte_range());
            script.env_writes.push(write);
        }
        let Some(consumer) = consumer else {
            continue;
        };
        match (consumer, output) {
            (Consumer::Shell, StageOutput::Parsed(text)) => {
                used_ranges.push(stage.byte_range());
                let printed = later
                    .iter()
                    .find(|s| feeds_shell(source, **s, 0))
                    .is_some_and(|s| {
                        stdout_is_just_printed(source, root, *s, place.stdout_printed)
                    });
                let input_place = Place {
                    stdout_printed: printed,
                    ..place
                };
                if let Some(consumer) = later
                    .iter()
                    .find_map(|stage| consumer_key(source, *stage, 0))
                {
                    super::input::queue(
                        text,
                        has_caller_expansion(*stage),
                        input_place,
                        consumer,
                        script,
                    );
                } else {
                    script.unread.push(Unread {
                        value: text,
                        parent: place.parent,
                    });
                }
            }
            (Consumer::Xargs(XargsTarget::Append(target_words)), StageOutput::Parsed(text)) => {
                used_ranges.push(stage.byte_range());
                super::super::consumer::push_xargs(target_words, text, place, script);
            }
            (consumer @ Consumer::Xargs(XargsTarget::Unread(_)), StageOutput::Parsed(text)) => {
                used_ranges.push(stage.byte_range());
                script.unread.push(Unread {
                    value: unread_value(&consumer, text),
                    parent: place.parent,
                });
            }
            (Consumer::Transformed, StageOutput::Parsed(text)) => {
                used_ranges.push(stage.byte_range());
                script.unread.push(Unread {
                    value: text,
                    parent: place.parent,
                });
            }
            (consumer, StageOutput::Unread(text)) => {
                used_ranges.push(stage.byte_range());
                script.unread.push(Unread {
                    value: unread_value(&consumer, text),
                    parent: place.parent,
                });
            }
            (consumer, StageOutput::None) if contains_printer(source, *stage) => {
                used_ranges.push(stage.byte_range());
                script.unread.push(Unread {
                    value: unread_value(&consumer, source.slice(stage.byte_range())),
                    parent: place.parent,
                });
            }
            (_, StageOutput::Suppressed | StageOutput::None) => {}
        }
    }
}

fn tee_environment_write(
    source: &Text,
    stage: Node<'_>,
    output: &StageOutput,
    kind: env_writes::TeeWrite,
    unknown_recorded: bool,
) -> Option<env_writes::EnvWrite> {
    if unknown_recorded {
        return match (output, kind) {
            (StageOutput::Parsed(text), env_writes::TeeWrite::Original)
                if !has_caller_expansion(stage) =>
            {
                Some(env_writes::write_from_text(text))
            }
            _ => None,
        };
    }
    match (output, kind) {
        (StageOutput::Parsed(text), env_writes::TeeWrite::Original)
            if !has_caller_expansion(stage) =>
        {
            Some(env_writes::write_from_text(text))
        }
        (StageOutput::Unread(_), _)
        | (StageOutput::Parsed(_), env_writes::TeeWrite::Original)
        | (StageOutput::Parsed(_), env_writes::TeeWrite::Transformed) => {
            Some(env_writes::unknown_write())
        }
        (StageOutput::None, _) if !passes_input_through(source, stage) => {
            Some(env_writes::unknown_write())
        }
        _ => None,
    }
}

fn unread_value(consumer: &Consumer, text: Text) -> Text {
    match consumer {
        Consumer::Shell | Consumer::Transformed => text,
        Consumer::Xargs(target) => Text::join([&target.unread_text(), &text].into_iter()),
    }
}
