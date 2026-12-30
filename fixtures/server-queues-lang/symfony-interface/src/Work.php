<?php
namespace App;
use Symfony\Component\Messenger\Handler\MessageHandlerInterface;
final class WorkHandler implements MessageHandlerInterface {
    public function __invoke(Work $message): void {}
}
