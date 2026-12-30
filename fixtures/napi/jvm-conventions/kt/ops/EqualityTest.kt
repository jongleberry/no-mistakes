package ops
import kotlin.test.Test
class EqualityTest {
    @Test fun verify() {
        val x = Value()
        check(x == x && x !== Value() && "$x".isNotEmpty())
    }
}
