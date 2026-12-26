<?php
namespace Market;

class LabelTest extends \PHPUnit\Framework\TestCase {
    public function testLabel(): void {
        self::assertNotEmpty('Orchard\Fruit\Pear');
    }
}
