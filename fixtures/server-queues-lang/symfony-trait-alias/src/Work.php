<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler]
final class WorkHandler {
    use HandlesWork { receive as __invoke; }
}
