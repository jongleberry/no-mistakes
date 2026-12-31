<?php
return static function ($routes) {
    $routes->import('../../src/Controller')->prefix('/api');
    $routes->import('../../src/Invokable/', 'attribute')->prefix($dynamic);
};
