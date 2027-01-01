<?php
namespace App;
use Symfony\Component\Messenger\Envelope as Packet;
use Symfony\Component\Messenger\MessageBusInterface;
function publish(MessageBusInterface $bus): void {
    $bus->dispatch(Packet::wrap(new Work(), []));
    $bus->dispatch(new Missing());
}
