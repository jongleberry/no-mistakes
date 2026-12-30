<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(handles: Work::class)]
#[AsMessageHandler]
final class WorkHandler {
    public function __invoke(Second $message): void {}
}
