<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
return new class {
    public function __invoke(Work $message): void {}
};
