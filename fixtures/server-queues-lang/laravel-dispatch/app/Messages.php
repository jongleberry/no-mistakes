<?php
namespace Demo;
use Illuminate\Contracts\Queue\ShouldQueueAfterCommit as Deferred;
use Illuminate\Foundation\Events\Dispatchable as Notify;
class Archived { use Notify; }
class Archive implements Deferred {
    use \Illuminate\Foundation\Bus\Dispatchable;
    public function handle() {}
}
