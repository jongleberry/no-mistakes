package mural
import kotlin.test.Test
class PropertyTest {
    @Test fun verify() {
        check(Locked().color == "blue")
    }
}
