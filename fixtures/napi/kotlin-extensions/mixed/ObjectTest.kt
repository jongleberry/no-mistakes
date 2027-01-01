package mixed
import paint.Palette.coat
class ObjectTest {
    @kotlin.test.Test fun verify() { check("ink".coat() == false) }
}
