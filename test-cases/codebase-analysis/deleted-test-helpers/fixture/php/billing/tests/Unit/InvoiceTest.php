<?php

namespace Billing\Tests\Unit;

use PHPUnit\Framework\TestCase;
use Tests\Support\CartFactory;

final class InvoiceTest extends TestCase
{
    public function testInvoice(): void
    {
        self::assertCount(0, CartFactory::make());
    }
}
