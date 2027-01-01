package mural
import kotlin.test.Test
class MemberTest {
    @Test fun verify() {
        val item: Panel? = Panel()
        check(item?.title() == "inside")
        check(Panel().color == "inside")
        check(Panel().paint("ink") == "ink")
    }
}
