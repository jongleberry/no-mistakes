<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler]
final class WorkHandler {
    use HandlesWork;
}

trait HandlesWork {
    public function __invoke(Work $message): void {}
}
