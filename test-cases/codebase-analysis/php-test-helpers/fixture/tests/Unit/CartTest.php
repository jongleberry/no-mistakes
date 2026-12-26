<?php

namespace Tests\Unit;

use PHPUnit\Framework\TestCase;
use Tests\Support\CartFactory;

class CartTest extends TestCase
{
    public function testTotal(): void
    {
        $this->assertSame(1, CartFactory::make()->total());
    }
}
