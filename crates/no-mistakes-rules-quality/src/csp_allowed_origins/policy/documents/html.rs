use html5ever::tendril::StrTendril;
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{
    BufferQueue, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use serde_yaml::{Mapping, Value};
use std::cell::{Cell, RefCell};

/// Each tag as an object of its attributes, because `http-equiv` and `content`
/// are two of them, and each script as a string. Comments and the text of the
/// page hold no policy.
pub(super) fn parse(text: &str) -> Vec<Value> {
    let input = BufferQueue::default();
    input.push_back(StrTendril::from_slice(text));
    let tokenizer = Tokenizer::new(Sink::default(), TokenizerOpts::default());
    // The sink never pauses the tokenizer, so one call reads everything.
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.end_script();
    tokenizer.sink.values.take()
}

#[derive(Default)]
struct Sink {
    values: RefCell<Vec<Value>>,
    script: RefCell<String>,
    in_script: Cell<bool>,
}

impl Sink {
    fn end_script(&self) {
        self.in_script.set(false);
        let script = self.script.take();
        if !script.is_empty() {
            self.values.borrow_mut().push(Value::from(script));
        }
    }

    fn start_tag(&self, tag: &Tag) -> TokenSinkResult<()> {
        let attributes: Mapping = tag
            .attrs
            .iter()
            .map(|attribute| {
                let name = Value::from(&*attribute.name.local);
                (name, Value::from(&*attribute.value))
            })
            .collect();
        self.values.borrow_mut().push(Value::Mapping(attributes));
        match &*tag.name {
            "script" => {
                self.in_script.set(true);
                TokenSinkResult::RawData(RawKind::ScriptData)
            }
            "style" => TokenSinkResult::RawData(RawKind::Rawtext),
            "title" | "textarea" => TokenSinkResult::RawData(RawKind::Rcdata),
            _ => TokenSinkResult::Continue,
        }
    }
}

impl TokenSink for Sink {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        match token {
            Token::TagToken(tag) if tag.kind == TagKind::StartTag => return self.start_tag(&tag),
            Token::TagToken(_) => self.end_script(),
            Token::CharacterTokens(text) if self.in_script.get() => {
                self.script.borrow_mut().push_str(&text);
            }
            _ => {}
        }
        TokenSinkResult::Continue
    }
}
