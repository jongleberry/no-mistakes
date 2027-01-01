<?php
namespace Tasks;
use Illuminate\Foundation\Bus\Dispatchable;
class Ping { use Dispatchable; }
Ping::dispatch();
\Signals\Ping::dispatch();
Missing::dispatch();
