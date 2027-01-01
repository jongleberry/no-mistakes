<?php
namespace App;
use Symfony\Component\Messenger\Attribute\AsMessageHandler;

#[AsMessageHandler]
final class Inherited extends \Vendor\BaseHandler {}

#[AsMessageHandler(method: 'handle')]
final class UsesTrait {
    use \Vendor\HandlesWork;
}
