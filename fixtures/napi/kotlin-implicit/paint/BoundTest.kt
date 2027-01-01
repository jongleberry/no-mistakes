package paint
import kotlin.test.Test
class BoundTest {
    @Test fun verify() {
        with("ink") {
            val measure = ::shade
            check(measure() == 3)
        }
    }
}
