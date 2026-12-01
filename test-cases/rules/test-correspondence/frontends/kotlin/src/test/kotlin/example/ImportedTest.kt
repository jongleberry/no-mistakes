package example

import example.importedAnswer as expected

fun testsImportedAnswer() = check(expected() == 42)
