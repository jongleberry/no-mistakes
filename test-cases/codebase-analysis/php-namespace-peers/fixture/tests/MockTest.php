<?php
namespace Orchard;

final class MockTest extends \PHPUnit\Framework\TestCase {
    public function testSeedMock(): void {
        self::assertIsObject($this->createMock('Orchard\Seed'));
    }
}
