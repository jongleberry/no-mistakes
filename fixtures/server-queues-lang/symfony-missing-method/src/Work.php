<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(method: 'absent')]
final class WorkHandler {
    public function __invoke(Missing $message): void {}
}
