<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
if (!class_exists(WorkHandler::class)) {
    #[AsMessageHandler]
    final class WorkHandler {
        public function __invoke(Work $message): void {}
    }
}
