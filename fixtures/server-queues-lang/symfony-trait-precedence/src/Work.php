<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
trait First {
    public function __invoke(Work $message): void {}
}
trait Second {
    public function __invoke(Missing $message): void {}
}
#[AsMessageHandler]
final class Receiver {
    use First, Second { First::__invoke insteadof Second; }
}
