open class Base(val size: Int)

fun make(flag: Boolean) = object : Base(if (flag) 1 else 0) {
    val value = if (flag) 1 else 0
}

// café
