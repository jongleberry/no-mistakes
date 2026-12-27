<?php
use PHPUnit\Framework\TestCase;

class MathTest extends TestCase {
    public function testFirst() { $this->assertSame(42, score()); }
    public function testSecond() { $this->assertSame(42, score()); }
    public function testLater() { $this->markTestSkipped('pending'); }
    public function testIncomplete() { $this->markTestIncomplete(); }
    public function helper() { $this->markTestSkipped(); }
}
