package paint
import kotlin.test.Test
class ImplicitTest {
    @Test fun verify() { with("ink") { check(shade() == 3) } }
}
