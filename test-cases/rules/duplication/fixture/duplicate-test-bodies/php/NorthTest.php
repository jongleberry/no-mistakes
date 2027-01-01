<?php
namespace Orders {
    use PHPUnit\Framework\TestCase;

    final class NorthTest extends TestCase {
        protected function setUp(): void {
            parent::setUp();
            $this->subtotal = 120;
            $this->shipping = 15;
            $this->discount = 10;
        }

        public function testTotal(): void {
            $total = $this->subtotal + $this->shipping - $this->discount;
            $this->assertSame(125, $total);
        }
    }
}
