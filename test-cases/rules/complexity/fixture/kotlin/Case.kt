interface Cost {
    fun cost(n: Int): Int
}
object Case {
    fun price(items: List<Int?>): Int {
        var result = 0
        for (n in items) {
            val item = n ?: continue
            result += when (item) {
                1, 2 -> 1
                3 -> 3
                else -> 0
            }
        }
        items.map { if (it == null) 0 else it }
        return result
    }
}

class Price(val size: Int) {
    init {
        if (size < 0) error("negative")
    }
    constructor(value: String) : this(value.toInt()) {
        if (value.isEmpty()) error("empty")
    }
    val premium: Int
        get() = if (size > 5) 10 else 0
    val surcharge: Int
        get() = if (size > 5) 10 else 0
    companion object {
        fun small(value: Int) = value == 0 || value == 1
    }
}

class Flag(val n: Int) {
    constructor(flag: Boolean) : this(if (flag) 1 else 0)
}

fun outer(flag: Boolean) {
    class Local {
        val value = if (flag) 1 else 0
    }
}

annotation class Enabled(val active: Boolean)

@Enabled(true || false)
fun plain() = 1
