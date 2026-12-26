package com.example.greet;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.example.greet.Greeting;
import org.junit.jupiter.api.Test;

class GreetingTest {
    @Test
    void text() {
        assertEquals("hello", Greeting.text());
    }
}
