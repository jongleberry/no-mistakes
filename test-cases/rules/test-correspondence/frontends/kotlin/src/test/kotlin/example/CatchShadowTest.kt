package example

class CatchShadowTest {
    fun verify() {
        try { throw Exception() } catch (CatchValue: Exception) {
            check(CatchValue.message != null)
        }
    }
}
