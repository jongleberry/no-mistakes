<?php class KnownClientTest { function testCall() { $client->request('GET', '/known/status/health'); } }
