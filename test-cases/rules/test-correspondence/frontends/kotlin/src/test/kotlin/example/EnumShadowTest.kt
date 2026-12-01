package example

enum class TestEnumShadow {
    ONE;
    fun verify() = check(enumScore() == 42)
    fun enumScore() = 42
}
