<?php namespace App;
class MockTest extends NAMESPACE\Base {
    public function testMock(): void {
        PARENT::setUp();
        $this->createMock('App\Foo');
    }
}
