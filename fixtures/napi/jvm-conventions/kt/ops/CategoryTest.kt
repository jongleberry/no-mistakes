package ops
@org.junit.runner.RunWith(value = org.junit.experimental.categories.Categories::class)
abstract class CategoryTest {
    @kotlin.test.Test fun inherited() = check(true)
}
