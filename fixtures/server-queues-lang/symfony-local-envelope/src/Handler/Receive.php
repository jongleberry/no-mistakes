<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(handles: null)]
final class Receive {
    public function __invoke(Work $message): void {}
}
