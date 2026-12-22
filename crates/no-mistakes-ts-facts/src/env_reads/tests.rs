use super::collect;
use std::path::Path;

fn names(source: &str) -> Vec<String> {
    collect(Path::new("x.js"), source)
        .names
        .into_iter()
        .collect()
}

#[test]
fn collects_literal_reads_and_not_writes_or_shadowed_process() {
    assert_eq!(names("console.log(process.env.TOKEN)"), ["TOKEN"]);
    assert_eq!(names("console.log(process.env['TOKEN'])"), ["TOKEN"]);
    assert_eq!(names("console.log(process['env'].TOKEN)"), ["TOKEN"]);
    assert_eq!(names("console.log(process['env']['TOKEN'])"), ["TOKEN"]);
    assert!(names("process.env.TOKEN = 'x'").is_empty());
    assert_eq!(names("process.env.TOKEN += 'x'"), ["TOKEN"]);
    assert_eq!(names("process.env.TOKEN++"), ["TOKEN"]);
    assert!(names("delete process.env.TOKEN").is_empty());
    assert!(names("const process={env:{TOKEN:'x'}};process.env.TOKEN").is_empty());
}

#[test]
fn marks_dynamic_and_whole_env_reads_unknown() {
    for source in [
        "console.log(process.env[name])",
        "console.log(Object.keys(process.env))",
        "const {TOKEN} = process.env",
    ] {
        let scan = collect(Path::new("x.js"), source);
        assert!(scan.unknown, "{source}");
    }
    assert!(collect(Path::new("x.js"), "process.env[").unparseable);
}

#[test]
fn collects_explicit_process_and_env_bindings() {
    for source in [
        "import process from 'node:process'; console.log(process.env.TOKEN)",
        "import * as process from 'process'; console.log(process.env.TOKEN)",
        "import { env } from 'node:process'; console.log(env.TOKEN)",
        "const process = require('node:process'); console.log(process.env.TOKEN)",
        "const { env } = require('process'); console.log(env.TOKEN)",
    ] {
        assert_eq!(names(source), ["TOKEN"], "{source}");
    }
}

#[test]
fn marks_process_object_escape_unknown() {
    for source in [
        "const { env } = process",
        "Object.keys(process)",
        "import { env } from 'node:process'; Object.keys(env)",
    ] {
        assert!(collect(Path::new("x.js"), source).unknown, "{source}");
    }
}

#[test]
fn semantic_errors_are_unparseable() {
    assert!(collect(Path::new("x.js"), "const x = 1; const x = 2;").unparseable);
}

#[test]
fn collects_process_bindings_and_rejects_other_declarations() {
    for source in [
        "import { process } from 'node:process'; console.log(process.env.TOKEN)",
        "const { process } = require('node:process'); console.log(process.env.TOKEN)",
        "const { 'env': env } = require('node:process'); console.log(env.TOKEN)",
        "const { ['env']: env } = require('node:process'); console.log(env.TOKEN)",
    ] {
        assert_eq!(names(source), ["TOKEN"], "{source}");
    }
    for source in [
        "import { versions } from 'node:process'; console.log(versions.env.TOKEN)",
        "import { env } from 'not-process'; console.log(env.TOKEN)",
        "function read(process) { return process.env.TOKEN }",
        "const [env] = require('node:process'); console.log(env.TOKEN)",
        "const { env = {} } = require('node:process'); console.log(env.TOKEN)",
        "const { [name]: env } = require('node:process'); console.log(env.TOKEN)",
        "const process = wrapper.require('node:process'); console.log(process.env.TOKEN)",
    ] {
        assert!(names(source).is_empty(), "{source}");
    }
}
