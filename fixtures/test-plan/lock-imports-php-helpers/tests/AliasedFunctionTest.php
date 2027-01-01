<?php
namespace Tests;

use function Harbor\aliased_lamp as build_lamp;

class AliasedFunctionTest {
    public function testAlias() {
        return build_lamp();
    }
}
