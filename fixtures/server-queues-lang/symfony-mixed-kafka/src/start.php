<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
use Symfony\Component\Messenger\MessageBusInterface;

final class Sent {}
final class Received {}

function publish(MessageBusInterface $bus, $message, $producer, $consumer): void {
    $bus->dispatch(new Sent());
    $bus->dispatch($message);
    $producer->newTopic("warehouse.out");
    $consumer->subscribe(["warehouse.in"]);
}

#[AsMessageHandler]
final class KnownHandler {
    public function __invoke(Received $message): void {}
}

#[AsMessageHandler]
final class OpaqueHandler {
    public function __invoke($message): void {}
}
