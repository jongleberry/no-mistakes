<?php
namespace Tests;

use App\Other\LocalClock;
use PHPUnit\Framework\TestCase;

class LocalClockTest extends TestCase
{
    public function testNow(): void
    {
        self::assertIsObject((new LocalClock())->now());
    }
}
