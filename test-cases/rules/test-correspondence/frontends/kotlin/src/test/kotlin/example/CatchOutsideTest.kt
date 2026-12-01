package example

class CatchOutsideTest {
    fun verify() {
        try { throw Exception() } catch (OutsideValue: Exception) {
            check(OutsideValue.message != null)
        }
        OutsideValue()
    }
}
