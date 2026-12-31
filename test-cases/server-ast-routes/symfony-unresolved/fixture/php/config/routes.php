<?php
return function ($routes) {
    $dir = '../src/';
    $routes->import($dir, null)->prefix('/api');
};
