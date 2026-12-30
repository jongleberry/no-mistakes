<?php
namespace App;
use App\Work as Job;
use Symfony\Component\Messenger\MessageBusInterface;
function publish(MessageBusInterface $bus): void {
    $bus->dispatch(new Job());
    $bus->dispatch(new Missing());
}
