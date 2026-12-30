<?php
class Inline {
    #[Route('/inline/{id<\d+>}')]
    public function byId() {}
    #[Route('/pages/{page<\d+>?1}')]
    public function pages() {}
}
