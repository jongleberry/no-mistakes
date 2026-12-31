<?php
use Symfony\Component\HttpFoundation\Request;
class Methods {
    #[Route('/method-const', methods: [Request::METHOD_GET])]
    public function read() {}
    #[Route(methods: [self::VERB], path: '/unknown-method')]
    public function write() {}
}
