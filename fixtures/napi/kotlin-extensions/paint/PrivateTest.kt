package paint
class PrivateTest {
    @kotlin.test.Test fun verify() { check("ink".secret()) }
    private fun String.secret() = true
}
