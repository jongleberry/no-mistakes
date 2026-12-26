<?php
namespace Orchard;

final class LocalTest extends \PHPUnit\Framework\TestCase {
    public function testFruit(): void {
        self::assertIsObject(new Apple());
    }
}
