<?php
use PHPUnit\Framework\Attributes\Before;
use PHPUnit\Framework\Attributes\Depends;
use PHPUnit\Framework\Attributes\RequiresPhp;
use PHPUnit\Framework\TestCase;

class MetadataTest extends TestCase {
    #[Before]
    public function prepare(): void { $this->markTestSkipped(); }

    #[RequiresPhp('>= 8.4')]
    public function testRuntime() { $this->assertTrue(available()); }

    #[Depends('testRuntime')]
    public function testConsumer() { $this->assertTrue(connected()); }

    /** @test */
    public function legacy() { $this->markTestSkipped(); }
}
