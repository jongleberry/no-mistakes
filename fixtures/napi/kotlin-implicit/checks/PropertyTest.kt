package checks
import paint.gloss as finish
import kotlin.test.Test
class PropertyTest {
    @Test fun verify() { check(with("ink") { finish } == 3) }
}
