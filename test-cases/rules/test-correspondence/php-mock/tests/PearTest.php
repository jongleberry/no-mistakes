<?php
namespace Market;

class PearTest extends \PHPUnit\Framework\TestCase {
    public function testPear(): void {
        self::assertIsObject($this->createMock('Orchard\Fruit\Pear'));
    }
}
