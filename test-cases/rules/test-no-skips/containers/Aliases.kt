import kotlin.test.Test
import kotlin.test.Ignore
import org.junit.jupiter.api.Disabled

@Disabled
class Modern {
    @Test @Disabled fun offline() { verify() }
}

@org.junit.Ignore
class Vintage {
    @Test @org.junit.Ignore fun later() { checkLater() }
}

@Ignore
class Reverse {
    @org.junit.jupiter.api.Test @Ignore fun ignored() { checkReverse() }
}

open class Parent {
    @Test fun inherited() { verifyParent() }
}

@Disabled
class Child : Parent()

@Disabled
class Outer {
    @org.junit.jupiter.api.Nested
    inner class NestedCases {
        @Test fun nested() { verifyNested() }
    }
}

@Disabled
class Remote : External()
