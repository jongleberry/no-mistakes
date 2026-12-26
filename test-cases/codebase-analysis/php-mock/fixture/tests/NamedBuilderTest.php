<?php
namespace Market;

class NamedBuilderTest extends \PHPUnit\Framework\TestCase {
    public function testFruit(): void {
        self::assertIsObject($this->getMockBuilder(className: 'Orchard\Fruit\Pear')->getMock());
    }
}
