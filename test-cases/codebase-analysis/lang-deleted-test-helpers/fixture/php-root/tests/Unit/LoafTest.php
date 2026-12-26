<?php
namespace Bakery\Tests\Unit;

use Bakery\Support\LoafFactory;
use PHPUnit\Framework\TestCase;

final class LoafTest extends TestCase
{
    public function testLoaf(): void
    {
        self::assertSame([], LoafFactory::make());
    }
}
