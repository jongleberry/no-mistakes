<?php
namespace App;
trait Status {
    #[Route('/status', methods: ['GET'])]
    public function status() {}
}
