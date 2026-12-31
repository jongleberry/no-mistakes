<?php class BrokenClientTest { function testCall() { $client->request('GET', '/api/broken/status'); } }
