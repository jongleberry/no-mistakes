<?php
namespace Market;
use Orchard\Fruit\Pear;
class KnownTest extends \PHPUnit\Framework\TestCase {
    public function testPear(): void {
        self::assertIsObject(new Pear());
    }
}
