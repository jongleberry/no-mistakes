<?php
namespace Market;

class NamedPartialMockTest extends Base {
    public function testFruit(): void {
        self::assertIsObject(
            $this->createPartialMock(methods: ['ripen'], originalClassName: 'Orchard\Fruit\Pear')
        );
    }
}
