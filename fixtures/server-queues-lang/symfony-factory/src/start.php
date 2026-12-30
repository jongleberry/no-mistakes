<?php
namespace App;
function publish($bus): void {
    $factory = new MessageFactory();
    $bus->dispatch($factory->create());
    $bus->dispatch($factory?->create());
    $message = $factory->create();
    $bus->dispatch($message);
    $other = $factory?->create();
    $bus->dispatch($other);
}
