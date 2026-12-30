<?php
#[Route('/broken')]
class Broken {
    #[Route(path: '/status', methods: ['GET'])]
    public function status() {}
}
