<?php class DynamicClientTest { function testCall() { $client->request('GET', '/dynamic/ping/status'); } }
