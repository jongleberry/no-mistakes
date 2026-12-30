<?php
namespace App;
use Symfony\Component\EventDispatcher\EventDispatcher;
use Symfony\Contracts\EventDispatcher\EventDispatcherInterface as Events;
use Symfony\Component\Messenger\MessageBusInterface;

function send(Events $dispatcher, $event) {
    $e = new OrderPlaced();
    $alias = $dispatcher;
    $alias->dispatch($event);
    $dispatcher->dispatch($e);
    $dispatcher->dispatch($event);
}
final class Publisher {
    private ?Events $events;
    public function publish($event, Events $dispatcher) {
        $this->events?->dispatch(new OrderPlaced());
        $this->events?->dispatch($event);
        $dispatcher->dispatch($event);
        $copy = $this->events;
        $copy->dispatch($event);
        (new EventDispatcher())->dispatch($event);
        $local = new EventDispatcher();
        $local->dispatch($event);
        $local->dispatch(new OrderPlaced());
    }
}
function typed(MessageBusInterface $dispatcher) {
    $dispatcher->dispatch(new TypedJob());
}
function untyped($dispatcher) {
    $dispatcher->dispatch(new UntypedJob());
}
