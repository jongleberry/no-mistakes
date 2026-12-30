<?php
namespace App;
use Symfony\Bundle\FrameworkBundle\Controller\AbstractController;
#[Route('/vendor')]
class Vendor extends AbstractController {
    #[Route(path: '/status', methods: ['GET'])]
    public function status() {}
}
