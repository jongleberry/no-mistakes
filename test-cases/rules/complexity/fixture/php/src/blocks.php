<?php
namespace C {
class Service {
    public function route($x) { return $x && ready() ? 1 : 0; }
}
}
namespace D {
class Service {
    public function route($x) { return $x && ready() ? 1 : 0; }
}
}

// café
