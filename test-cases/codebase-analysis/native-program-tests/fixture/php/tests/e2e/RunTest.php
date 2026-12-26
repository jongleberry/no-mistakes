<?php

use PHPUnit\Framework\TestCase;

class RunTest extends TestCase
{
    public function test_run(): void
    {
        $this->assertSame("hello\n", shell_exec("php bin/greet.php"));
    }
}
