<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
final class WorkHandler {
    #[AsMessageHandler]
    public function handleWork(namespace\Work $message, Missing $context): void {}
}
