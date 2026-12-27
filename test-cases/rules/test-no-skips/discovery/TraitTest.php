<?php
use Support\SharedTests as Cases;
class TraitTest extends \PHPUnit\Framework\TestCase {
    use Cases, \Support\Setup;
    public function testEnabled() { $this->assertTrue(enabled()); }
}

class CleanupTest extends \PHPUnit\Framework\TestCase {
    public static function tearDownAfterClass(): void { self::markTestIncomplete(); }
    public function testCleanup() { $this->assertTrue(clean()); }
}
