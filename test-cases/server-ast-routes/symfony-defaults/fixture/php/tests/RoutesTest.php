<?php
class RoutesTest extends \Symfony\Bundle\FrameworkBundle\Test\WebTestCase {
    public function testRoutes(): void {
        $client = static::createClient();
        $client->request('GET', '/v1');
        $client->request('GET', '/v1/blog/pages');
        $client->request('GET', '/v1/blog/archive');
        $client->request('GET', '/v1/blog/archives');
        $client->request('GET', '/v1/admin');
        $client->request('GET', '/v1/admin/users');
        $client->request('GET', '/v1/search');
    }
}
