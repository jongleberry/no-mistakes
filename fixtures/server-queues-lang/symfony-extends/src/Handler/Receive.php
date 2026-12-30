<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler]
final class Receive {
    public function __invoke(Event $message): void {}
}
