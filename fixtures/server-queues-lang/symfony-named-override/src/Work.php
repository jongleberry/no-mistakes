<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(method: "handleWork", handles: Work::class)]
final class WorkHandler {
    public function handleWork(object $message): void {}
    public function __invoke(Missing $message): void {}
}
