<?php class StatusClientTest { function testCall() { $client->request('GET', '/status/health'); } }
