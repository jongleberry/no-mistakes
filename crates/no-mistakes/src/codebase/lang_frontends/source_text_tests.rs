use super::{compiler_accepts, python_declares_encoding};
use std::path::Path;

#[test]
fn python_accepts_other_encodings_only_when_a_leading_comment_names_one() {
    for source in [
        &b"# -*- coding: latin-1 -*-\n"[..],
        b"#!/usr/bin/env python3\n# vim: set fileencoding=iso-8859-1 :\n",
        b"\n# coding=cp1252\n",
        b"\r\n# coding=cp1252\r\n",
        b"# coding: latin-1\n# coding: utf-8\n",
        b"# Jos\xe9\n# -*- coding: latin-1 -*-\nX = 1\n",
        b"# Jos\xe9, coding: latin-1\nX = 1\n",
    ] {
        assert!(python_declares_encoding(source), "{source:?}");
    }
    for source in [
        &b"# caf\xe9\n"[..],
        b"# coding: utf-8\n# caf\xe9\n",
        b"# -*- coding: UTF8 -*-\n",
        b"import os\n# coding: latin-1\n",
        b"#\n#\n# coding: latin-1\n",
        b"encoding = 'coding: latin-1'\n",
    ] {
        assert!(!python_declares_encoding(source), "{source:?}");
    }
}

#[test]
fn manifest_encoding_policy_matches_each_toolchain() {
    let latin1 = b"// caf\xe9\n";
    let little_endian = b"\xFF\xFEm\0";
    let big_endian = b"\xFE\xFF\0m";
    for (manifest, accepts_latin1) in [
        ("go.mod", true),
        ("pom.xml", true),
        ("build.gradle.kts", true),
        ("Cargo.toml", false),
        ("composer.json", false),
        ("pubspec.yaml", false),
        ("mix.exs", false),
    ] {
        let path = Path::new(manifest);
        assert_eq!(compiler_accepts(path, latin1), accepts_latin1, "{manifest}");
        assert!(!compiler_accepts(path, little_endian), "{manifest} utf16le");
        assert!(!compiler_accepts(path, big_endian), "{manifest} utf16be");
    }
}
