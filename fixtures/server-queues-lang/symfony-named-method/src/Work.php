<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(method: 'handleWork')]
final class WorkHandler {
    public function handleWork(Work $message): void {}
    public function __invoke(Missing $message): void {}
}
