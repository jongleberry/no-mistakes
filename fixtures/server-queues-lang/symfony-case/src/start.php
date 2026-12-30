<?php
namespace App;
use Symfony\Component\Messenger\MessageBusInterface;
function publish(MessageBusInterface $bus): void {
    $bus->dispatch(new work());
    $bus->dispatch(new Missing());
}
