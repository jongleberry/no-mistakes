<?php
#[Route('/status')]
class Status {
    #[Route(path: '/health', methods: ['GET'])]
    public function health() {}
}
