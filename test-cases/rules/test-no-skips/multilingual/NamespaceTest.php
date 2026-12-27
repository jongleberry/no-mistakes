<?php
namespace Tests {
    use PHPUnit\Framework\TestCase;
    class NamespaceTest extends TestCase {
        public function testLater() { $this->markTestSkipped('namespace'); }
        public function testA() { $this->assertTrue(active()); }
        public function testB() { $this->assertTrue(active()); }
    }
}
namespace Other {
    class Client extends TestCase {
        public function testIgnore() { $this->markTestSkipped('application'); }
    }
}
