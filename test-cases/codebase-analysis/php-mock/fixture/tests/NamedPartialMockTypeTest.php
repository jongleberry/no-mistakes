<?php
namespace Market;

class NamedPartialMockTypeTest extends Base {
    public function testFruit(): void {
        self::assertIsObject(
            $this->createPartialMock(methods: ['ripen'], type: 'Orchard\Fruit\Pear')
        );
    }
}
