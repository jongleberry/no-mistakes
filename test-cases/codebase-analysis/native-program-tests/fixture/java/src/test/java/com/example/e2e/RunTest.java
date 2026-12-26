package com.example.e2e;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class RunTest {
    @Test
    void run() throws Exception {
        Process process = new ProcessBuilder("java", "-cp", "target/classes", "com.example.greet.Main").start();
        assertEquals("hello\n", new String(process.getInputStream().readAllBytes()));
    }
}
