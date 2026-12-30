package local
import org.junit.runner.RunWith
import org.junit.runners.Parameterized

@RunWith(Parameterized::class)
abstract class BaseVatTest {
    enum class Band { LOW, HIGH }
    annotation class Category(val band: Band)
    companion object {
        @JvmStatic @Parameterized.Parameters fun data() = listOf(arrayOf(1))
    }
    @JvmField @Parameterized.Parameter var rate: Int = 0
    @org.junit.Test fun low() = check(rate > 0)
}
