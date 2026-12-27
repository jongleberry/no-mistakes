<?php
namespace App\Utils;
use PHPUnit\Framework\TestCase;
class TimerTest extends TestCase
{
    public function testTimer(): void
    {
        self::assertIsObject(new Timer());
    }
}
