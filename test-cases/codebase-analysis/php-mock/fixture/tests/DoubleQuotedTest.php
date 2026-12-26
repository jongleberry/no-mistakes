<?php
namespace Market;

class DoubleQuotedTest extends Base {
    public function testFruit(): void {
        self::assertIsObject($this->createMock("Orchard\Fruit\Pear"));
    }
}
