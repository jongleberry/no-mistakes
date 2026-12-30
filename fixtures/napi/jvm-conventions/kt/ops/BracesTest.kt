package ops
import kotlin.test.Test
class BracesTest {
    @Test fun verify() { with(Value()) { check("${label}" == "ink") } }
}
