<?php
namespace Market;

class FigTest extends \PHPUnit\Framework\TestCase {
    public function testFig(): void {
        self::assertIsObject($this->createMock(other: 'Orchard\Fruit\Fig'));
    }
}
