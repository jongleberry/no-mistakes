<?php
return static function ($routes) {
    $routes->import('../../src/Dynamic', 'attribute')->prefix($dynamic);
};
