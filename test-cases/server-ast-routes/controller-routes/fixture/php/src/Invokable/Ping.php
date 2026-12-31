<?php
#[Route('/ping', methods: ['POST'])]
class Ping {
    public function __invoke() {}
}
