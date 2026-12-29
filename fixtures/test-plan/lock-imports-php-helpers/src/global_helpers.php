<?php
use Glint\Flame\Lamp;

function global_lamp(): Lamp {
    return new Lamp();
}

const GLOBAL_TTL = 90;

define('Harbor\\DEFINED_TTL', 120);
