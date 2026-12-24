package com.example.shop

import kotlin.test.Test
import kotlin.test.assertEquals

class CartTest {
    @Test
    fun cart() {
        assertEquals(0, CartFixtures.items())
    }
}
