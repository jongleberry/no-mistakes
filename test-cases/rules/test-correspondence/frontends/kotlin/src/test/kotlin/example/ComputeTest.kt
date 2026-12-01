package example

fun testsCompute() {
    val run = ::compute
    check(run() == 4)
}
