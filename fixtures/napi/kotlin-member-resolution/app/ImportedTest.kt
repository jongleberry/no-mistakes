package mural
import mural.frame
import kotlin.test.Test
class ImportedTest {
    @Test fun verify() {
        check("b".frame() == "[b]")
    }
}
