<?php
namespace App;
use Symfony\Component\Routing\Attribute\Route;

#[Route('/blog', defaults: ['year' => 2025])]
class Blog {
    #[Route('/pages/{page}')]
    public function index(int $page = 1) {}

    #[Route(['en' => '/archive/{year}/{month}', 'fr' => '/archives/{year}/{month}'], defaults: ['month' => 1])]
    public function archive() {}

    #[Route('/{year}/entry/{id}')]
    public function entry(array $filters = []) {}

    public function __invoke() {}
}
