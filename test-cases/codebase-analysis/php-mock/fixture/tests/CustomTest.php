<?php
namespace Market;

class CustomTest extends Base {
    public function testFruit(): void {
        self::assertIsObject($this->createMock('Orchard\\Fruit\\Pear'));
    }
}
