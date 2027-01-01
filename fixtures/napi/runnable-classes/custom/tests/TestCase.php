<?php
namespace Tests;
use PHPUnit\Framework\TestCase as BaseTestCase;
abstract class TestCase extends BaseTestCase {
    public function testInherited(): void { self::assertTrue(true); }
}
