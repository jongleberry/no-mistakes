<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
trait HandlesWork {
    public function __invoke(Work $message): void {}
}
