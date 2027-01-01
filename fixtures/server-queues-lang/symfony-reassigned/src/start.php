<?php
namespace App;
use Symfony\Component\Messenger\MessageBusInterface;
function publish(MessageBusInterface $bus): void {
    $m = new Work();
    $m = readMessage();
    $bus->dispatch($m);
    $bus->dispatch(new Missing());
}
