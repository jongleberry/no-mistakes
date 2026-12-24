<?php

namespace Tests\Unit;

use PHPUnit\Framework\TestCase;
use Tests\Support\CartFactory;

final class CartTest extends TestCase
{
    public function testCart(): void
    {
        self::assertSame([], CartFactory::make());
    }
}
