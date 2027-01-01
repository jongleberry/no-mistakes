<?php
#[Route(self::BASE)]
class Unknown {
    #[Route('/kept', methods: ['GET'])]
    public function kept() {}
}
