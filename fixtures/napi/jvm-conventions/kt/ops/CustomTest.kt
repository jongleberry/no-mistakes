package ops
@org.junit.runner.RunWith(LocalRunner::class)
abstract class CustomTest {
    @kotlin.test.Test fun inherited() = check(true)
}
