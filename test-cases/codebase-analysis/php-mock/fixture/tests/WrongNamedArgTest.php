<?php
namespace Market;

class WrongNamedArgTest extends Base {
    public function testWrongParameterNames(): void {
        self::assertIsObject($this->createPartialMock(methods: 'Orchard\Fruit\Pear'));
        self::assertIsObject($this->createMock(className: 'Orchard\Fruit\Pear'));
        self::assertIsObject($this->getMockBuilder(originalClassName: 'Orchard\Fruit\Pear'));
        self::assertIsObject($this->createStub(other: 'Orchard\Fruit\Pear'));
    }
}
