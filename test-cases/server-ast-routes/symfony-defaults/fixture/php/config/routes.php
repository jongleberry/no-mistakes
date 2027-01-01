<?php
return function ($routes) {
    $routes->import('../src/', 'attribute')->prefix('/v1');
    $routes->import('extra.php')->prefix('/other');
};
