package ops
@org.junit.runner.RunWith(value = org.springframework.test.context.junit4.SpringRunner::class)
abstract class SpringTest {
    @kotlin.test.Test fun inherited() = check(true)
}
