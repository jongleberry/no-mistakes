<?php
return Routes::config([
    'when@test' => [
        'local' => ['resource' => $controllerDir, 'prefix' => '/api'],
    ],
]);
