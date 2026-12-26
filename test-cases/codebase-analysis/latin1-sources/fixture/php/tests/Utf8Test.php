<?php

use Demo\Money;
use Demo\Price;
use PHPUnit\Framework\TestCase;

// The café till.
final class Utf8Test extends TestCase
{
    public function testTill(): void
    {
        $this->assertNotSame(Money::class, Price::class, "café");
    }
}
