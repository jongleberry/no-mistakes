<?php

use PHPUnit\Framework\TestCase;

final class PriceTest extends TestCase
{
    public function testPrice(): void
    {
        self::assertSame(1, (int) file_get_contents(__DIR__ . '/value.txt'));
    }
}
