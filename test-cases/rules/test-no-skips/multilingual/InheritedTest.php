<?php
namespace Support {
    abstract class BaseTest extends \PHPUnit\Framework\TestCase {}
    abstract class ApiTest extends BaseTest {}
}

namespace Tests {
    use Support\ApiTest as ParentTest;

    class InheritedTest extends ParentTest {
        public function testLater() { $this->markTestSkipped('offline'); }
        public function testFirst() { $this->assertTrue(connected()); }
        public function testSecond() { $this->assertTrue(connected()); }
    }
}

namespace Other {
    class BaseTest {}
    class Client extends BaseTest {
        public function testLater() { $this->markTestSkipped('application'); }
        public function testFirst() { $this->assertTrue(connected()); }
        public function testSecond() { $this->assertTrue(connected()); }
    }
}
