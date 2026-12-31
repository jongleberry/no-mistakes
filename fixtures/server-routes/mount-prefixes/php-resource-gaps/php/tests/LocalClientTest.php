<?php class LocalClientTest { function testCall() { $client->request('GET', '/api/local/ping'); } }
