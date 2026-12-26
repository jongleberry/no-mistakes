<?php
namespace Market;

use Orchard\Apple;

final class ImportedTest extends \PHPUnit\Framework\TestCase {
    public function testFruit(): void {
        self::assertIsObject(new Apple());
    }
}
