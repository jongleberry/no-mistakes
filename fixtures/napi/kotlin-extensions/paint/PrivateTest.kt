package paint
class PrivateTest {
    fun verify() = "ink".secret()
    private fun String.secret() = true
}
