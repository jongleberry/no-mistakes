package ops
import org.springframework.test.context.junit4.SpringJUnit4ClassRunner as Spring
@org.junit.runner.RunWith(Spring::class)
abstract class SpringAliasTest {
    @kotlin.test.Test fun inherited() = check(true)
}
