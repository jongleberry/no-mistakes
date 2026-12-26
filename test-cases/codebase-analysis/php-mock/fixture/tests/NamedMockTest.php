<?php
namespace Market;

class NamedMockTest extends Base {
    public function testFruit(): void {
        self::assertIsObject($this->createMock(originalClassName: 'Orchard\Fruit\Pear'));
    }
}
