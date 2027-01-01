<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
final class WorkHandler {
    #[AsMessageHandler]
    public function process(Work $message): void {}
    #[AsMessageHandler(handles: namespace\Second::class)]
    public function processSecond(object $message): void {}
    public function __invoke(Missing $message): void {}
}
