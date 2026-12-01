use regex::{Captures, Regex};

pub(super) struct CodePattern {
    prefix: Regex,
    call: Regex,
}

impl CodePattern {
    pub(super) fn new(prefix: &str, arguments: &str) -> Self {
        Self {
            prefix: Regex::new(prefix).expect("Kafka operation prefix"),
            call: Regex::new(&format!(r"\A(?:{prefix}){arguments}")).expect("Kafka call"),
        }
    }

    pub(super) fn captures<'a>(
        &'a self,
        source: &'a str,
        code: &'a str,
    ) -> impl Iterator<Item = (usize, Captures<'a>)> {
        let masked = source != code;
        let mut end = 0;
        self.prefix.find_iter(code).filter_map(move |candidate| {
            let start = candidate.start();
            if !masked && start < end {
                return None;
            }
            let captures = self.call.captures(&source[start..])?;
            end = start + captures.get(0).expect("whole Kafka call").end();
            Some((start, captures))
        })
    }
}
