<?php
#[Route('/local')]
class Ping {
    #[Route(path: '/ping', methods: ['GET'])]
    public function ping() {}
}
