<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
final class WorkHandler {
    use HandlesWork;
}
