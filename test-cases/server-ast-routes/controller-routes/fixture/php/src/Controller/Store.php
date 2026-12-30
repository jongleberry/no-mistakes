<?php
#[Route('/store')]
class Store {
    #[Route(path: '/bins', methods: ['GET'])]
    public function bins() {}
}
