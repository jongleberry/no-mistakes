<?php
#[Route('/ping')]
class Ping {
    #[Route(path: '/status', methods: ['GET'])]
    public function status() {}
}
