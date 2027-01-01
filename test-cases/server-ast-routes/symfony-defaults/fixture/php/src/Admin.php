<?php
namespace App;
use Symfony\Component\Routing\Attribute\Route;

trait Users {
    #[Route('/users')]
    public function users() {}
}

#[Route('/admin')]
class Admin {
    use Users;
    public function __invoke() {}
}
