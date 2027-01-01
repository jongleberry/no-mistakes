<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
abstract class BaseHandler {
    public function run(Work $message): void {}
}
