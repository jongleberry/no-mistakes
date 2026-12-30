package mixed
import paint.shade as wash
class AliasTest {
    @kotlin.test.Test fun verify() {
        val text: String? = "ink"
        check(text?.wash() == false)
    }
}
