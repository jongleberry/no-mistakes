<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
trait HandlesWork {
    public function receive(Work $message): void {}
}
