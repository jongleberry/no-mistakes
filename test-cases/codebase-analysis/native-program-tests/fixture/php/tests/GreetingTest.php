<?php

use App\Greeting;
use PHPUnit\Framework\TestCase;

class GreetingTest extends TestCase
{
    public function test_text(): void
    {
        $this->assertSame("hello", Greeting::text());
    }
}
