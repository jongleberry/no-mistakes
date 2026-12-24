package com.example.billing;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.example.shop.CartFixtures;
import org.junit.jupiter.api.Test;

class InvoiceTest {
    @Test
    void invoice() {
        assertEquals(0, CartFixtures.items());
    }
}
