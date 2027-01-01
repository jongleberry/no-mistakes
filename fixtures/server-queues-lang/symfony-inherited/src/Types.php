<?php
namespace App;
abstract class BaseHandler {
    public function __invoke(Work $message): void {}
}
final class Work {}
final class Missing {}
