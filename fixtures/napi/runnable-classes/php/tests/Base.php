<?php
namespace Sample;
use PHPUnit\Framework\TestCase;
abstract class Base extends TestCase {
    public function testAmount(): void { self::assertSame(1, Rate::N); }
}
