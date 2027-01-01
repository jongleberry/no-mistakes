<?php
class RoutesTest extends \Symfony\Bundle\FrameworkBundle\Test\WebTestCase {
    public function testRoutes(): void {
        $client = static::createClient();
        $client->request('GET', '/feed');
        $client->request('GET', '/articles/item');
        $client->request('GET', '/issue/3');
        $client->request('GET', '/blog/1/comments');
    }
}
