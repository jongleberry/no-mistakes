<?php class WrongMethodTest { function testCall() { $client->request('POST', '/api/broken/status'); } }
