<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(handles: 'App\\Work')]
final class WorkHandler {
    public function __invoke(object $message): void {}
}
