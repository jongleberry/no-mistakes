<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(method: 'run')]
final class WorkHandler {
    use HandlesWork;
}
