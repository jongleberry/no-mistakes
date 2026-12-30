<?php
#[Route('/plain')]
class Plain {
    #[Route(path: '/status', methods: ['GET'])]
    public function status() {}
}
