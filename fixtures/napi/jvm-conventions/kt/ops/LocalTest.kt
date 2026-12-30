package ops
import kotlin.test.Test
class LocalTest {
    @Test fun verify() {
        val (_, second) = Value()
        check(second == 1)
    }
}
