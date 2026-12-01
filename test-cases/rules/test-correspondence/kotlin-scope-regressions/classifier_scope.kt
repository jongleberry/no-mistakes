package example

class Container {
    class LocalType
    fun keep(value: LocalType) = value
}

fun local() {
    class BlockType
    val found: BlockType? = null
}

fun production(ValueType: Int, value: ValueType): ValueType = value
