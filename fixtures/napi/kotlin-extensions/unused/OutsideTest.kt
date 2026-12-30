package unused
class Ink {
    fun shade() = true
}
class OutsideTest {
    @kotlin.test.Test fun verify() { check(Ink().shade()) }
}
