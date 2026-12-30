<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(handles: External::MESSAGE)]
final class Receive {
    public function __invoke(Work $message): void {}
}
