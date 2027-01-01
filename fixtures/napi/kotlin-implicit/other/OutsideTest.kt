package other
import kotlin.test.Test
class OutsideTest {
    private fun shade() = 3
    @Test fun verify() { check(shade() == 1 + 2) }
}
