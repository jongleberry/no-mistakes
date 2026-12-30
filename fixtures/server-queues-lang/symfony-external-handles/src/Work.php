<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;
#[AsMessageHandler(method: 'run', handles: Work::class)]
final class WorkHandler extends VendorHandler {}
