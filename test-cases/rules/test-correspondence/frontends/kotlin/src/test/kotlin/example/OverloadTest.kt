package example

fun overloaded(value: Int) = value

fun testsOverloaded() {
    check(overloaded() == 4)
}
