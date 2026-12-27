<?php namespace App;
class CallerTest extends \PHPUnit\Framework\TestCase {
    public function testCaller(): void {
        (new Caller())->run(new Foo(), new Bar());
    }
}
