<?php
namespace Demo\Jobs;

use Illuminate\Contracts\Queue\ShouldQueue;

class Batch implements ShouldQueue
{
    use \Illuminate\Foundation\Bus\Dispatchable;

    public function next()
    {
        self::dispatch();
        static::dispatch();
    }
}
