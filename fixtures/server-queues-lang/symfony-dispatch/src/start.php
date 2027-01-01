<?php
namespace App;
use Symfony\Component\Messenger\MessageBusInterface;
function publish(MessageBusInterface $bus): void {
    $bus->dispatch(new Work());
    $headers = <<<HEADERS
Accept: */*
HEADERS;
    $bus->dispatch(new namespace\Work());
    $bus->dispatch(new Missing());
}
