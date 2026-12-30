package checks
import paint.Tint
import kotlin.test.Test
class ConfirmedTest {
    @Test fun verify() { check(Tint() is Tint) }
}
