<?php
use Symfony\Component\EventDispatcher\EventDispatcherInterface;
use Symfony\Component\Messenger\MessageBusInterface;
class Publisher {
    public function __construct(
        private readonly EventDispatcherInterface $events,
        private readonly MessageBusInterface $bus,
        private readonly ?EventDispatcherInterface $optional,
    ) {}
    public function publish(): void {
        $this->events->dispatch(new Notice(), 'changed');
        if ($this->optional !== null) {
            $this->optional->dispatch(new GuardedNotice());
        }
        $this->optional?->dispatch(new OptionalNotice());
        $this->bus->dispatch(new Work());
        $this->bus->dispatch/**/(new Commented());
        $example = 'dispatch(new QuotedExample())';
        $bus = $this->bus;
        $message = "{$bus->dispatch(new Embedded())}";
        $headers = <<<HEADERS
dispatch(new HeredocExample())
Accept: */*
HEADERS;
        $bus->dispatch(new AfterHeaders());
    }
}
