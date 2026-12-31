<?php
namespace App\Controller;
use App\Config\Routes;
#[Route(Routes::STATUS_PREFIX)]
class Status {
    #[Route(path: '/health', methods: ['GET'])]
    public function health() {}
}
