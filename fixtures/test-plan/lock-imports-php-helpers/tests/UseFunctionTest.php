<?php
namespace Tests;

use function Harbor\make_lamp;

class UseFunctionTest {
    public function testFn() {
        return make_lamp();
    }
}
