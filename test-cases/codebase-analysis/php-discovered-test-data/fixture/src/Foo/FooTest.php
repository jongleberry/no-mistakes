<?php

use PHPUnit\Framework\TestCase;

final class FooTest extends TestCase
{
    public function testData(): void
    {
        $file = getenv('DATA_NAME') ?: 'data';
        $data = json_decode(file_get_contents(__DIR__ . "/$file.json"), true);
        self::assertSame('ok', $data['value']);
    }
}
