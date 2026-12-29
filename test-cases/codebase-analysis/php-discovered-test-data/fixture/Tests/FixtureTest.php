<?php

use PHPUnit\Framework\TestCase;

final class FixtureTest extends TestCase
{
    public function testValue(): void
    {
        $file = getenv('FIXTURE_NAME') ?: 'value';
        self::assertSame('value: ok', trim(file_get_contents(__DIR__ . "/$file.yaml")));
    }
}
