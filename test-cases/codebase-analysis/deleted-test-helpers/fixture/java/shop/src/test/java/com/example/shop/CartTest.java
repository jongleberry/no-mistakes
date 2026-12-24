package com.example.shop;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class CartTest {
    @Test
    void cart() {
        assertEquals(0, CartFixtures.items());
    }
}
