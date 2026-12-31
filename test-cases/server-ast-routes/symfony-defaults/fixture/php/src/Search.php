<?php
namespace App;
use Symfony\Component\Routing\Attribute\Route;

#[Route('/search/{term}')]
class Search {
    public function __invoke(string $term = '') {}
}
