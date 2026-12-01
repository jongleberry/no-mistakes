package example

fun testsLabel(handler: (label: Int) -> Int) {
    check(label() == 4)
}
