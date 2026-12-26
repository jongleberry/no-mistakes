<?php
namespace Market;

class NamedMockTypeTest extends Base {
    public function testFruit(): void {
        self::assertIsObject($this->createMock(type: 'Orchard\Fruit\Pear'));
    }
}
