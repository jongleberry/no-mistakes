use super::*;

/// Each read as `source path`, with `require` or `import` in front.
fn reads(source: &str) -> Vec<String> {
    described(&member_reads(source).names)
}

pub(super) fn member_reads(source: &str) -> MemberReads {
    let path = std::path::Path::new("reads.tsx");
    let symbols = no_mistakes_ts_facts::ast::with_program(path, source, |program, source| {
        extract_planned_symbols(program, source, true)
    });
    symbols.unwrap().member_reads.unwrap()
}

pub(super) fn described(reads: &[MemberRead]) -> Vec<String> {
    reads
        .iter()
        .map(|read| {
            let keyword = if read.is_require { "require" } else { "import" };
            format!("{keyword} {} {}", read.source, read.path.join("."))
        })
        .collect()
}

#[test]
fn member_reads_are_collected_only_on_demand() {
    let source = "const lib = require(\"./lib\"); lib.a;";
    assert_eq!(extract_symbols(source, true).unwrap().member_reads, None);
    assert_eq!(reads(source), ["require ./lib a"]);
}

#[test]
fn members_and_patterns_are_reads_of_the_required_module() {
    assert_eq!(
        reads(
            r#"
const lib = require("./lib");
const { a, b: { c }, d = 1, [key]: e, ...rest } = lib;
rest.f();
lib?.g;
lib["h"];
lib[key].ignored;
<lib.Icon.Small />;
[lib];
"#,
        ),
        [
            "require ./lib *",
            "require ./lib Icon",
            "require ./lib Icon.Small",
            "require ./lib a",
            "require ./lib b",
            "require ./lib b.c",
            "require ./lib d",
            "require ./lib f",
            "require ./lib g",
            "require ./lib h",
        ],
    );
}

#[test]
fn a_binding_that_is_filled_later_is_read_in_every_function() {
    assert_eq!(
        reads(
            r#"
const use = () => lib.early;
let lib;
lib = require("./first");
if (test) lib = require("./second");
({ a, b: other, [key]: third } = require("./third"));
[first] = require("./fourth");
this.lib = require("./fifth");
"#,
        ),
        [
            "require ./first early",
            "require ./second early",
            "require ./third *",
            "require ./third a",
            "require ./third b",
        ],
    );
}

#[test]
fn imports_are_reads_of_their_default_name_and_namespace() {
    assert_eq!(
        reads(
            r#"
import whole, { nested } from "./lib";
import * as ns from "./ns";
whole.a;
nested.b;
ns.c;
const loaded = await import("./later");
loaded.d;
import("./then").then(({ e }) => e);
import("./then").then(function (m) { return m.f; });
import("./then").then(handler).then((value) => value.ignored);
import("./then").catch((error) => error.message);
import(name).then((value) => value.ignored);
"#,
        ),
        [
            "import ./later d",
            "import ./lib default.a",
            "import ./lib nested.b",
            "import ./ns c",
            "import ./then e",
            "import ./then f",
        ],
    );
}

#[test]
fn only_a_loader_named_require_reads_a_module() {
    assert_eq!(
        reads("const require = createRequire(import.meta.url);\nrequire(\"./lib\").a;\n"),
        ["require ./lib a"],
    );
    for helper in [
        "const require = makeRequire(import.meta.url)",
        "const require = nodeModule.createRequire(__filename)",
        "import { require } from \"./loader\"",
        "import { load as require } from \"./loader\"",
    ] {
        let source = format!("{helper};\nrequire(\"./lib\").a;\n");
        assert!(
            reads(&source).contains(&"require ./lib a".to_string()),
            "{source}"
        );
    }
    for ambient in ["const require: any", "function require(id: string): any"] {
        let source = format!("declare {ambient};\nrequire(\"./lib\").a;\n");
        assert_eq!(reads(&source), ["require ./lib a"], "{source}");
    }
    assert_eq!(
        reads("function require() {}\nrequire(\"./lib\").a;\n"),
        [""; 0]
    );
    assert_eq!(
        reads("const { require } = tools;\nrequire(\"./lib\").a;\n"),
        [""; 0]
    );
    assert_eq!(reads("const lib = tools;\nlib.a;\nthis.b;\n"), [""; 0]);
}

#[test]
fn an_object_that_holds_modules_reads_them_by_key() {
    assert_eq!(
        reads(
            r#"
const lib = { posts: require("./posts"), deep: { users: require("./users") }, [key]: other, run() {} };
lib.posts.a;
lib.deep.users.b;
lib.missing.c;
lib[name].d;
class Service {
  constructor() { this.teams = require("./teams"); getLib().teams = require("./teams"); }
  run() { return [this.teams.e, <this.teams.F />]; }
}
(dev ? require("./dev") : lib.posts).g;
(dev ? null : lib.posts).i;
const merged = Object.assign({}, require("./merged"));
merged.j;
(cached || (cached = require("./cached"))).h;
"#,
        ),
        [
            "require ./cached h",
            "require ./merged j",
            "require ./posts a",
            "require ./posts i",
            "require ./teams F",
            "require ./teams e",
            "require ./users b",
        ],
    );
}

#[test]
fn a_local_with_very_many_values_reads_any_name() {
    let steps: String = (0..80)
        .map(|step| format!("lib = lib.n{step};\n"))
        .collect();
    let reads = reads(&format!(
        "let lib = require(\"./lib\");\n{steps}lib.last;\n"
    ));
    assert!(reads.contains(&"require ./lib *".to_string()), "{reads:?}");
}
