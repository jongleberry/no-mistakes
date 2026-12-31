<?php
namespace App;
use Company\Shared\BaseController;
#[Route('/shared')]
class SharedParent extends BaseController {
    #[Route(path: '/own', methods: ['GET'])]
    public function own() {}
}
