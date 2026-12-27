<?php
use PHPUnit\Framework\TestCase as BaseTest;

class MathTest extends BaseTest {
    public function testFirst() { $this->assertSame(42, score()); }
    public function testSecond() { $this->assertSame(42, score()); }
    public function testLater() { $this->markTestSkipped('pending'); }
    public function testIncomplete() { $this->markTestIncomplete(); }
    public function testDeferred() { $deferred = fn() => $this->markTestSkipped("unused"); }
    public function helper() { $this->markTestSkipped(); }
}

class SetupTest extends BaseTest {
    protected function setUp(): void { $this->markTestSkipped("offline"); }
    public function testReady() { $this->assertTrue(ready()); }
}

class NetworkTest extends BaseTest {
    public function testFallback() {
        offline() && $this->markTestSkipped('offline');
        available() or $this->markTestIncomplete();
        $this->markTestSkipped('always') || unreachable();
    }
}

class HelperTest extends BaseTest {
    public function testHelper() {
        $helper = new class {
            public function unused() { $this->markTestSkipped("unused"); }
        };
        $this->assertNotNull($helper);
    }
}
