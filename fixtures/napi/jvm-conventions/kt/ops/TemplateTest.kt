package ops
import kotlin.test.Test
class TemplateTest {
    @Test fun verify() {
        with(Value()) { check("color $label!" == "color ink!") }
    }
}
