<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler]
final readonly class WorkHandler {
    public function __invoke(Work $message): void {}
}
