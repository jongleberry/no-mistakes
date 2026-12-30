<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(method: self::METHOD)]
final class WorkHandler {
    private const METHOD = 'handleWork';
    public function handleWork(Work $message): void {}
    public function __invoke(Missing $message): void {}
}
