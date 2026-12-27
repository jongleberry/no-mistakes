<?php
namespace Tests {
    use PHPUnit\Framework\{TestCase as BaseTest};
    class NamespaceTest extends BaseTest {
        public function testLater() { $this->markTestSkipped('namespace'); }
        public function testA() { $this->assertTrue(active()); }
        public function testB() { $this->assertTrue(active()); }
    }
}
namespace Other {
    class Client extends BaseTest {
        public function testIgnore() { $this->markTestSkipped('application'); }
    }
}
