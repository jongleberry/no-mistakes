<?php
namespace App;
use Symfony\Component\Messenger\Envelope;
use Symfony\Component\Messenger\Stamp\DelayStamp;
use Symfony\Component\Messenger\MessageBusInterface;
function publish(MessageBusInterface $bus): void {
    $bus->dispatch(new Envelope(new Work(), [new DelayStamp(1000)]));
    $bus->dispatch(new Missing());
}
