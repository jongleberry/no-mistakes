<?php
namespace App;
use Symfony\Component\Messenger\MessageBusInterface;
function publish(MessageBusInterface $bus): void {
    $m = new Work();
    $bus->dispatch($m);
    $bus->dispatch(new Missing());
}
