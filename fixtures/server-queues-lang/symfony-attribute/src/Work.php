<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(handles: namespace\Work::class)]
final class WorkHandler {
    public function __invoke(Missing $message): void {}
}
