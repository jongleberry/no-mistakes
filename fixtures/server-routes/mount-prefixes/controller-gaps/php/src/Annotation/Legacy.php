<?php
#[Route('/legacy')]
class Legacy {
    #[Route(path: '/visits', methods: ['GET'])]
    public function visits() {}
}
