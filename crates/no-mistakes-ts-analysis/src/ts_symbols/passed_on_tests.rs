use super::module_reads_tests::{described, module_reads};
use super::ModuleReads;

/// Each module that the exports pass on whole, with the keys that hold it.
fn passed_on(source: &str) -> Vec<String> {
    let ModuleReads { passed_on, .. } = module_reads(source);
    let described = described(&passed_on).into_iter().zip(&passed_on);
    described
        .map(|(read, module)| format!("{} = {}", module.within.join("."), read.trim_end()))
        .collect()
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
        (
            "const api = Object.assign({}, posts);\nmodule.exports = api;",
            vec![" = require ./posts"],
        ),
        (
            "const api = {};\nObject.assign(api, posts);\nmodule.exports = api;",
            vec![" = require ./posts"],
        ),
        (
            "const api = wrap({}, posts);\nmodule.exports = api;",
            vec![],
        ),
        (
            "const api = {};\nmerge(api, posts);\nmodule.exports = api;",
            vec![],
        ),
        ("Object.assign(getApi(), posts);", vec![]),
        ("module.exports = () => ({ ...posts });", vec![]),
        ("module.exports = [posts];", vec![]),
    ] {
        let source = format!("const posts = require(\"./posts\");\n{source}\n");
        assert_eq!(passed_on(&source), expected, "{source}");
    }
}
