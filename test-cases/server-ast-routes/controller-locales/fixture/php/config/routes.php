<?php
return function ($routes) {
    $routes->import('../src/Php/', 'attribute')->prefix('/web')->exclude('../src/Php/Hidden.php');
};
