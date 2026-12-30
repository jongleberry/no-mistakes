<?php
namespace Tests;

use Harbor\{function grouped_lamp, const GROUPED_TTL};

class GroupedUseTest {
    public function testGrouped() {
        return [grouped_lamp(), GROUPED_TTL];
    }
}
