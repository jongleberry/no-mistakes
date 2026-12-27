<?php
namespace Feature;
use Tests\TestCase;

class ExternalTest extends TestCase {
    public function testFirst() { $this->assertTrue(active()); }
    public function testSecond() { $this->assertTrue(active()); }
}

class Application {
    use \Support\Unused;
}
