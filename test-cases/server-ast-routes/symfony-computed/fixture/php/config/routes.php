<?php
return function ($routes) {
    $dir = '../src/';
    $routes->import($dir)->prefix('/api');
};
