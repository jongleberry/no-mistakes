<?php

use Demo\Money;
use Demo\Price;
use PHPUnit\Framework\TestCase;

// The café till.
final class Latin1Test extends TestCase
{
    public function testTill(): void
    {
        $this->assertNotSame(Money::class, Price::class, "café");
    }
}
