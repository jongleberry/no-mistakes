<?php
namespace Tests;

use const Harbor\ALIASED_TTL as TTL;

class AliasedConstTest {
    public function testAliasConst() {
        return TTL;
    }
}
