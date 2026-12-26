<?php
namespace Market;

class DoubleQuotedNamedTest extends Base {
    public function testFruit(): void {
        self::assertIsObject($this->createMock(type: "Orchard\\Fruit\\Pear"));
    }
}
