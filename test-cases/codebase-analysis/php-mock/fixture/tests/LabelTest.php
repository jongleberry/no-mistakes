<?php
namespace Market;

class LabelTest extends \PHPUnit\Framework\TestCase {
    public function testLabel(): void {
        self::assertNotEmpty('Orchard\Fruit\Pear');
    }
}

class Unrelated extends Other {
    public function build(): void {
        $this->getMockBuilder('Orchard\Fruit\Pear');
    }
}
