<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(method: External::METHOD)]
final class Receive {
    public function __invoke(Missing $message): void {}
}
