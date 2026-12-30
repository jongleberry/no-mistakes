<?php
namespace Tests;

class DynamicCallTest {
    public function testDynamic() {
        return call_user_func('Harbor\\dynamic_lamp');
    }
}
