<?php
use PHPUnit\Framework\Attributes\Test;
use PHPUnit\Framework\Attributes\Test as Check;
class GroupedTest extends \Support\Base {
    #[Test] public function offline() { $this->markTestSkipped(); }
    #[Check] public function first() { $this->assertTrue(active()); }
    #[\PHPUnit\Framework\Attributes\Test] public function second() { $this->assertTrue(active()); }
    #[Other\Test] public function helper() { $this->markTestSkipped(); }
    #[Test] protected function hidden() { $this->markTestSkipped(); }
    public function testMock() { $this->createMock('Orchard\Fruit\Pear'); }
}
class RemoteTest extends Tests\TestCase {
    public function testLater() { $this->markTestSkipped(); }
}
