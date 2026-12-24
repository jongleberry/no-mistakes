package com.example.billing

import com.example.shop.CartFixtures
import kotlin.test.Test
import kotlin.test.assertEquals

class InvoiceTest {
    @Test
    fun invoice() {
        assertEquals(0, CartFixtures.items())
    }
}
