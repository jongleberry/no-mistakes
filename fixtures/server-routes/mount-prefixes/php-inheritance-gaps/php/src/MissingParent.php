<?php
namespace App;
#[Route('/parent')]
class MissingParent extends BaseController {
    #[Route(path: '/own', methods: ['GET'])]
    public function own() {}
}
