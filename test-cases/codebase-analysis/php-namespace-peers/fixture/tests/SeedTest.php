<?php
namespace Orchard;

final class SeedTest extends \PHPUnit\Framework\TestCase {
    public function testSeed(): void {
        self::assertIsObject(new Seed());
    }
}
