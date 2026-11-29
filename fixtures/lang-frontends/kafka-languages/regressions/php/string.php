<?php
$example = 'café $producer->newTopic("ghost.example");';
$nowdoc = <<<'TEXT'
It's ready.
$producer->newTopic("ghost.nowdoc");
TEXT;
$producer->newTopic("php.real");
$name = "{$producer->newTopic('php.interpolation')->getName()}";
$nested = "{$producer->describe('newTopic("ghost.nested")')}";
