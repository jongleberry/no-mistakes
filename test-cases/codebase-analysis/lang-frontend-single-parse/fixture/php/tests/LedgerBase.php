<?php
namespace Demo\Tests;

use PHPUnit\Framework\TestCase;

abstract class LedgerBase extends TestCase
{
    protected function baseAmount(): int
    {
        return 10;
    }
}
