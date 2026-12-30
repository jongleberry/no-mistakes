<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
trait HandlesWork {
    #[AsMessageHandler]
    public function run(Work $message): void {}
}
