<?php
function make() {
    $unused = function ($n) {
        return $n ? 2 : 1;
    };
    $used = function ($n) {
        return $n ? 2 : 1;
    };
    $arrow = fn($n) =>
        $n ? 2 : 1;
    return $used(1);
}
make();
