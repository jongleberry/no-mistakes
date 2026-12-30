<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(handles: self::MESSAGE)]
final class WorkHandler {
    private const MESSAGE = Work::class;
    public function __invoke(Work $message): void {}
}
