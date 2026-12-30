<?php
namespace App;
trait Endpoints {
    #[Route]
    public function index() {}
    #[Route('/hidden')]
    public function hidden() {}
    #[Route('/alias')]
    public function original() {}
}
trait Nested { use Endpoints; }
abstract class Base {
    #[Route('/inherited')]
    public function inherited() {}
}
#[Route('/nested')]
class Shapes extends Base {
    use Nested { original as copy; }
    public function hidden() {}
    public function original() {}
}
#[Route]
class Items {
    #[Route("/items/{id<\d+>}", methods: 'GET')]
    #[Route(path: ['en' => '/items', 'fr' => '/articles'])]
    public function listItems() {}
}
#[Route(name: 'home')]
class Home {
    #[Route('/home')]
    public function __invoke() {}
}
#[Route('/orders')]
class Orders {
    #[Route]
    public function index() {}
}
#[Route('/ping')]
class Ping {
    public function __invoke() {}
}
