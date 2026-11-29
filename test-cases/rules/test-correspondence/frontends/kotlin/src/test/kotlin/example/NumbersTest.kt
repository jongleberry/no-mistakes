package example

fun unrelated(answer: () -> Int) = answer()

fun testsAnswer() = check(answer() == 42)
