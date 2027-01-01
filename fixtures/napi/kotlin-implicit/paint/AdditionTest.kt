package paint
import kotlin.test.Test
class AdditionTest {
    @Test fun verify() {
        val a = Ink(1)
        val b = Ink(2)
        check((a + b).amount == 3)
    }
}
