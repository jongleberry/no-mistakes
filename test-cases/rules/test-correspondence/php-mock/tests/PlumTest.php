<?php
namespace Market;

class PlumTest extends \PHPUnit\Framework\TestCase {
    public function testPlum(): void {
        self::assertIsObject($this->createMock(originalClassName: 'Orchard\Fruit\Plum'));
    }
}
