<?php
namespace App;
#[Route('/trait')]
class MissingTraitUser {
    use EndpointTrait;
    #[Route(path: '/own', methods: ['GET'])]
    public function own() {}
}
