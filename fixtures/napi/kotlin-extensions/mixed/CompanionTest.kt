package mixed
import paint.Brush.Companion.trace
class CompanionTest {
    @kotlin.test.Test fun verify() { check("ink".trace() == false) }
}
