package demo

import kotlin.test.Test
import kotlin.test.assertEquals

class AccountTest {
    @Test
    fun namesMembers() {
        assertEquals("member", Account(User()).name())
    }
}
