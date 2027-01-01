<?php
namespace App;
use Symfony\Component\Routing\Attribute\Route;

class Home {
    #[Route('/{locale}')]
    public function home(string $locale = 'en') {}
}
