package com.example.e2e

import kotlin.test.Test
import kotlin.test.assertEquals

class RunTest {
    @Test
    fun run() {
        val process = ProcessBuilder("java", "-cp", "build/classes", "com.example.greet.MainKt").start()
        assertEquals("hello\n", process.inputStream.bufferedReader().readText())
    }
}
