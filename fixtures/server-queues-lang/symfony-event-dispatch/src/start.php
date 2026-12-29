<?php
use Symfony\Component\EventDispatcher\EventDispatcherInterface;
use Symfony\Component\Messenger\MessageBusInterface;
class Publisher {
    public function __construct(
        private readonly EventDispatcherInterface $events,
        private readonly MessageBusInterface $bus,
    ) {}
    public function publish(): void {
        $this->events->dispatch(new Notice(), 'changed');
        $this->bus->dispatch(new Work());
    }
}
