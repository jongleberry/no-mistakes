<?php
class RoutesTest extends \Symfony\Bundle\FrameworkBundle\Test\WebTestCase {
    public function testRoutes(): void {
        $client = static::createClient();
        $client->request('GET', '/api/ping');
    }
}
