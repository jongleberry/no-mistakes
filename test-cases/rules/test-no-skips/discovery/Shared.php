<?php
namespace Support;
use PHPUnit\Framework\Attributes\Test;

trait SharedTests {
    public function testOne() { $this->assertTrue(ready()); }
    #[Test] public function nextCase() { $this->markTestSkipped(); }
}

trait Setup {
    protected function setUp(): void { $this->markTestSkipped(); }
}

trait Unused {
    public function testHelper() { $this->markTestSkipped(); }
}
