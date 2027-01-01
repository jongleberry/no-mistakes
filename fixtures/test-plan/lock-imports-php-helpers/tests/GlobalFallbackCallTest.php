<?php
namespace Tests;

class GlobalFallbackCallTest {
    public function testGlobalCall() {
        return global_lamp();
    }
}
