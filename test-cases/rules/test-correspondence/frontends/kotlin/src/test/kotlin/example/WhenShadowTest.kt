package example

fun testsWhenShadow() {
    when (val branchAnswer = { 42 }) {
        else -> check(branchAnswer() == 42)
    }
}
