<?php
namespace A;
class Service {
    public function route($x) { return $x && ready() ? 1 : 0; }
}
namespace B;
class Service {
    public function route($x) { return $x && ready() ? 1 : 0; }
}
