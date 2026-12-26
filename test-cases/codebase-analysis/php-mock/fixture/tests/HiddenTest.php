<?php
namespace Market;
class HiddenTest extends \PHPUnit\Framework\TestCase {
    public function testFruit(): void {
        self::assertIsObject($this->getMockBuilder('Orchard\Fruit\Pear')->getMock());
    }
}
