<?php
namespace App;
use Symfony\Component\Routing\Attribute\Route;

#[Route('/ping')]
class Ping {
    public function __invoke() {}
}
