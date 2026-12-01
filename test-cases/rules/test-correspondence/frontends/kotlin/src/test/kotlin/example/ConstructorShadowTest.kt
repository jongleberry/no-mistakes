package example

class ConstructorShadowTest(private val measureConstructor: () -> Int) {
    fun verify() = check(measureConstructor() == 42)
}
