use super::*;

/// Each read as `source path`, with `require` or `import` in front.
fn reads(source: &str) -> Vec<String> {
    described(&extract_symbols(source, true).unwrap().module_reads)
}

/// Each module that the exports pass on whole, with the keys that hold it.
fn passed_on(source: &str) -> Vec<String> {
    let passed_on = extract_symbols(source, true).unwrap().passed_on;
    let described = described(&passed_on).into_iter().zip(&passed_on);
    described
        .map(|(read, module)| format!("{} = {}", module.within.join("."), read.trim_end()))
        .collect()
}

fn described(reads: &[ModuleRead]) -> Vec<String> {
    reads
        .iter()
        .map(|read| {
            let keyword = if read.is_require { "require" } else { "import" };
            format!("{keyword} {} {}", read.source, read.path.join("."))
        })
        .collect()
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
(cached || (cached = require("./cached"))).h;
"#,
        ),
        [
            "require ./cached h",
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

#[test]
fn exports_pass_on_whole_modules() {
    for (source, expected) in [
        (
            "module.exports = { a, ...posts, ...require(\"./users\").all };",
            vec![" = require ./posts", " = require ./users all"],
        ),
        ("module.exports = posts;", vec![" = require ./posts"]),
        (
            "exports = module.exports = posts;",
            vec![" = require ./posts"],
        ),
        (
            "module.exports = exports = Object.freeze({ ...posts });",
            vec![" = require ./posts"],
        ),
        (
            "module.exports = dev ? posts : null;",
            vec![" = require ./posts"],
        ),
        (
            "Object.assign(module.exports, posts);",
            vec![" = require ./posts"],
        ),
        ("Object.assign(exports, posts);", vec![" = require ./posts"]),
        (
            "exports.group = { ...posts };",
            vec!["group = require ./posts"],
        ),
        (
            "module.exports.group = { posts };",
            vec!["group.posts = require ./posts"],
        ),
        (
            "module.exports = dev ? posts : require(\"./users\");",
            vec![],
        ),
        (
            "if (dev) module.exports = posts; else module.exports = require(\"./users\");",
            vec![],
        ),
        (
            "if (dev) module.exports = { ...posts, a }; else module.exports = { ...posts, b };",
            vec![" = require ./posts"],
        ),
        (
            "if (dev) Object.assign(exports, posts);",
            vec![" = require ./posts"],
        ),
        ("export = { ...posts };", vec![" = require ./posts"]),
        (
            "export default { ...posts };",
            vec!["default = require ./posts"],
        ),
        ("export default function run() {}", vec![]),
        ("exports = posts;", vec![]),
        ("other.exports = posts;", vec![]),
        ("Object.assign(target, posts);", vec![]),
        ("module.exports = () => ({ ...posts });", vec![]),
        ("module.exports = [posts];", vec![]),
    ] {
        let source = format!("const posts = require(\"./posts\");\n{source}\n");
        assert_eq!(passed_on(&source), expected, "{source}");
    }
}
