<?php
$producer->newTopic("ghost.${tenant}");
$producer->newTopic("ghost.$_tenant");
$producer->newTopic("ghost.\$prefix.$tenant");
$producer->newTopic("php.literal.$1");
