<?php
namespace App;
use App\Work as Job;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(handles: Job::class)]
readonly class WorkHandler {
    public function __invoke(object $message): void {}
}
