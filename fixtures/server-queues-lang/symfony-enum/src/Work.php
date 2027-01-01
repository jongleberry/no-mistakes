<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
enum Receiver {
    case Worker;
    public function __invoke(Work $message): void {}
}
