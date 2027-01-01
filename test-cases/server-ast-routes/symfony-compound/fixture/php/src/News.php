<?php
namespace App;
use Symfony\Component\Routing\Attribute\Route;

class News {
    #[Route('/feed/{category?all}.{_format?xml}')]
    public function feed() {}

    #[Route('/articles/{slug}.{_format}', defaults: ['_format' => 'html'])]
    public function article() {}

    #[Route('/issue/{id}-{rev}')]
    public function issue(int $rev = 1) {}
}
