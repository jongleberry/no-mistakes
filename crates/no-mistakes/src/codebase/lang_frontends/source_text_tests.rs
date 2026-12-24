use super::python_declares_encoding;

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
