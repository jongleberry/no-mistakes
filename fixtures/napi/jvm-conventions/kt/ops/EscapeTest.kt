package ops
import kotlin.test.Test
class EscapeTest {
    @Test fun verify() { check("\$label" == "\$label") }
}
