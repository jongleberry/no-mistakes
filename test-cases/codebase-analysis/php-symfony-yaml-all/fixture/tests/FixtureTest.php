<?php

final class FixtureTest extends TestCase
{
    public function test_fixture(): void
    {
        $this->assertNotEmpty(file_get_contents(__DIR__ . '/value.yaml'));
    }
}
