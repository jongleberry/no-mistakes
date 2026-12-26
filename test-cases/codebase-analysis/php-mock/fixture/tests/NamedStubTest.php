<?php
namespace Market;

class NamedStubTest extends Base {
    public function testFruit(): void {
        self::assertIsObject($this->createStub(originalClassName: 'Orchard\Fruit\Pear'));
    }
}
