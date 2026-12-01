package example

fun unrelated(answer: () -> Int) = answer()

fun testsAnswer() {
    when (val answer = 0) {
        else -> check(answer == 0)
    }
    check(answer() == 42)
}
