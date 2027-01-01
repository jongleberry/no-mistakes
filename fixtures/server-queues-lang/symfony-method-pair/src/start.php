<?php
namespace App;
use Symfony\Component\Messenger\MessageBusInterface;
function publish(MessageBusInterface $bus): void {
    $bus->dispatch(new Work());
    $bus->dispatch(new Second());
    $bus->dispatch(new Missing());
}
