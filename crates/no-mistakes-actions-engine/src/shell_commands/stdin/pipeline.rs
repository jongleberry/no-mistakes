//! Consumes `echo`/`printf` pipeline stages feeding a shell or `xargs`.

use super::super::consumer::{consumer_key, feeds_shell, pipeline_consumer, Consumer, XargsTarget};
use super::super::{Place, Script, Text, Unread};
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
    for (index, stage) in stages.iter().enumerate() {
        let later = &stages[index + 1..];
        let Some(consumer) = pipeline_consumer(source, later) else {
            continue;
        };
        let output = stage_stdout(source, *stage, place.depth, place.ifs_modified);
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

fn unread_value(consumer: &Consumer, text: Text) -> Text {
    match consumer {
        Consumer::Shell | Consumer::Transformed => text,
        Consumer::Xargs(target) => Text::join([&target.unread_text(), &text].into_iter()),
    }
}
