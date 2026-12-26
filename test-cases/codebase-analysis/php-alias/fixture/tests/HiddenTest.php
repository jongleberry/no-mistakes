<?php
namespace Market;
use Orchard\Fruit as F;
class HiddenTest extends \PHPUnit\Framework\TestCase {
    public function testFruit(): void {
        self::assertIsObject(new F\Pear());
    }
}
