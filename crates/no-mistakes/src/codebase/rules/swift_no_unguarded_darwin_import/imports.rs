use super::conditions::parse_condition;
pub(super) use no_mistakes_rules_quality::swift_no_unguarded_darwin_import::Proof;
use regex::Regex;
use std::sync::LazyLock;

const IDENTIFIER: &str = r"[_\p{XID_Start}][_\p{XID_Continue}]*";

static MODULE_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"\A{IDENTIFIER}\z")).expect("Swift module identifier"));

static EVENTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        concat!(
            r"(?P<directive>#(?:if|elseif|else|endif))(?:[\x00\x0B\t\r\n (!;}})\].]|$)|",
            r"\bimport[\x00\x0B\t\r\n ]+",
            r"(?:(?:typealias|struct|class|enum|protocol|let|var|func)[\x00\x0B\t\r\n ]+)?",
            r"(?P<module>{0}|\x60{0}\x60)(?:[\x00\x0B\t\r\n .;]|$)"
        ),
        IDENTIFIER,
    ))
    .expect("Swift directives and imports")
});

pub(super) fn valid_module_name(name: &str) -> bool {
    MODULE_NAME.is_match(name)
}

pub(super) fn evaluate_imports<'a, T>(
    code: &'a str,
    mut evaluate: impl FnMut(usize, &'a str, &[Proof<'a>]) -> Option<T> + 'a,
) -> impl Iterator<Item = T> + 'a
where
    T: 'a,
{
    let mut guards = Vec::new();
    let mut previous_offset = 0;
    let mut line = 1;
    EVENTS.captures_iter(code).filter_map(move |event| {
        let matched = event.get(0).expect("event match");
        line +=
            memchr::memchr_iter(b'\n', &code.as_bytes()[previous_offset..matched.start()]).count();
        previous_offset = matched.start();
        if let Some(directive) = event.name("directive") {
            update_guards(&mut guards, directive.as_str(), &code[directive.end()..]);
            return None;
        }
        let module = event
            .name("module")
            .expect("import module")
            .as_str()
            .trim_matches('`');
        evaluate(line, module, &guards)
    })
}

fn update_guards<'a>(guards: &mut Vec<Proof<'a>>, directive: &str, tail: &'a str) {
    if directive != "#if" {
        guards.pop();
    }
    if directive != "#endif" {
        let proof = if directive == "#else" {
            Proof::None
        } else {
            parse_condition(tail)
        };
        guards.push(proof);
    }
}
