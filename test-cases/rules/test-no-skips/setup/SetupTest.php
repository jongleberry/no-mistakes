<?php
use PHPUnit\Framework\TestCase;

class SetupTest extends TestCase {
    public static function setUpBeforeClass(): void {
        self::markTestSkipped('offline');
    }
    protected function setUp(): void {
        if (offline()) {
            static::markTestSkipped('offline');
        }
    }
    public function testConnection() { $this->assertTrue(connected()); }
}

class ReadyTest extends TestCase {
    protected function setUp(): void { $this->assertTrue(ready()); }
    public function testReady() { $this->assertTrue(ready()); }
}

class GuardedTest extends TestCase {
    public static function setUpBeforeClass(): void {
        if (offline()) {
            parent::markTestIncomplete('offline');
        }
    }
    public function testService() { $this->assertTrue(serviceReady()); }
}
