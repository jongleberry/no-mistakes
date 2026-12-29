<?php
use Illuminate\Contracts\Queue\ShouldQueueAfterCommit;
class Flush implements ShouldQueueAfterCommit {}
class Flushed { use \Illuminate\Foundation\Events\Dispatchable; }
