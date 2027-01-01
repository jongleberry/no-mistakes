<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
trait HandlesWork {
    public function run(Work $message): void {}
}
