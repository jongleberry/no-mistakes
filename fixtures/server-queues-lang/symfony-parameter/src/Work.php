<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler]
final class WorkHandler {
    public function __invoke(namespace\Work $message): void {}
}
