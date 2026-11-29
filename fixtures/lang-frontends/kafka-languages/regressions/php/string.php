<?php
$example = 'café $producer->newTopic("ghost.example");';
$producer->newTopic("php.real");
$name = "{$producer->newTopic('php.interpolation')->getName()}";
$nested = "{$producer->describe('newTopic("ghost.nested")')}";
