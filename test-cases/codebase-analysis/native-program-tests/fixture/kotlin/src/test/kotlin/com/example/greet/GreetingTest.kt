package com.example.greet

import com.example.greet.Greeting
import kotlin.test.Test
import kotlin.test.assertEquals

class GreetingTest {
    @Test
    fun text() = assertEquals("hello", Greeting.text())
}
