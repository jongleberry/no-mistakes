<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(method: self::RUN)]
final class Receive {
    private const RUN = 'run';
    public function run(Work $message): void {}
    public function __invoke(Missing $message): void {}
}
