<?php
namespace App;
use Symfony\Component\Routing\Attribute\Route;

class Pages {
    const DEFAULTS = ['page' => 1];
    const KEY = 'page';

    #[Route('/list/{page}', defaults: self::DEFAULTS)]
    public function index() {}

    #[Route('/more/{page}/{size}', defaults: [self::KEY => 1, 'size' => 20])]
    public function more() {}
}
