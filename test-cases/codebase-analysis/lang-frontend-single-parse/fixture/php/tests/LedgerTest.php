<?php
namespace Demo\Tests;

use Demo\Ledger;

final class LedgerTest extends LedgerBase
{
    public function testTotal(): void
    {
        $ledger = new Ledger();
        self::assertSame(10, $ledger->total($this->baseAmount()));
    }
}
