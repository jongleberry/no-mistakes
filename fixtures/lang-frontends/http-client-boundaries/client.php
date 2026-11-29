<?php
Http::get("/users?name=O'Reilly");
$client->request('GET', '/teams?name="operations"');
Http::get("/ignored?name=O'Reilly" . $suffix);
