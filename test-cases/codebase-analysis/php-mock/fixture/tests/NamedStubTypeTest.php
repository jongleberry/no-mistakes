<?php
namespace Market;

class NamedStubTypeTest extends Base {
    public function testFruit(): void {
        self::assertIsObject($this->createStub(type: 'Orchard\Fruit\Pear'));
    }
}
