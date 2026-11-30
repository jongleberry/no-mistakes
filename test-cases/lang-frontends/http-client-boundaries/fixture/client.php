<?php
Http::get("/users?name=O'Reilly");
$client->request('GET', '/teams?name="operations"');
Http::get("/ignored?name=O'Reilly" . $suffix);
Http::get("/escaped-php?pattern=\"quoted\"");
$client->request('GET', '/escaped-request?pattern=\d+');
