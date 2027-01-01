package ops
@org.junit.jupiter.api.DisplayName("Suite RunWith")
abstract class BaseTest {
    @kotlin.test.Test fun inherited() = check(true)
}
