<?php
namespace App;
use Symfony\Component\Routing\Attribute\Route;

#[Route('/blog/{page?1}')]
class Comments {
    #[Route('/comments')]
    public function listComments() {}
}
