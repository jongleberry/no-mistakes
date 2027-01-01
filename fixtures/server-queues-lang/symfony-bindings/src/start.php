<?php
namespace App;
function conditional($bus, $flag) {
    if ($flag) { $m = new Work(); }
    $bus->dispatch($m);
}
function parameter($bus, $m) {
    $m = new Work();
    $bus->dispatch($m);
}
function iterate($bus, $items) {
    $key = new Work();
    $value = new Work();
    foreach ($items as $key => $value) {
        $bus->dispatch($key);
        $bus->dispatch($value);
    }
}
function unpack($bus) {
    $m = new Work();
    [$m] = build();
    $bus->dispatch($m);
}
function shared($bus) {
    global $m;
    $m = new Work();
    $bus->dispatch($m);
    static $other;
    $other = new Work();
    $bus->dispatch($other);
}
function caught($bus) {
    $m = new Work();
    try { run(); } catch (Failure $m) {}
    $bus->dispatch($m);
}
function mutate(&$message) { $message = readMessage(); }
function reference($bus) {
    $m = new Work();
    mutate($m);
    $bus->dispatch($m);
}
