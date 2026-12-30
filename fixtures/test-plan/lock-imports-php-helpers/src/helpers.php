<?php
namespace Harbor;

use Glint\Flame\Lamp;

function make_lamp(): Lamp {
    return new Lamp();
}

function grouped_lamp(): Lamp {
    return new Lamp();
}

function aliased_lamp(): Lamp {
    return new Lamp();
}

const LAMP_TTL = 30;
const GROUPED_TTL = 45;
const ALIASED_TTL = 60;
