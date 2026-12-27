<?php
namespace App\Feeds;
class Consumer implements Contract {
    use Helper;
    public function run(Input $value): Output {
        try {
            if ($value instanceof Check) {
                return Factory::create();
            }
        } catch (Failure $error) {
            throw $error;
        }
        throw new \LogicException();
    }
}
