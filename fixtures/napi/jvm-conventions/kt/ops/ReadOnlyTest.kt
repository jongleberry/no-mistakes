package ops
import kotlin.test.Test
class ReadOnlyTest {
    @Test fun verify() {
        val score by Value()
        check(score == 1)
    }
}
