<?php
namespace Tests;

use App\Other\Clock;
use PHPUnit\Framework\TestCase;

class ClockTest extends TestCase
{
    public function testNow(): void
    {
        self::assertIsObject((new Clock())->now());
    }
}
