<?php
\Illuminate\Support\Facades\DB::transaction(function () {
    \App\Jobs\Tile::dispatch(1);
    \App\Jobs\Tile::dispatch(2)->afterCommit();
    Fake::dispatch(3);
    defer(function () { \App\Jobs\Tile::dispatch(4); });
});
\App\Jobs\Tile::dispatch(5);
\Illuminate\Support\Facades\DB::transaction($callback);
\Illuminate\Support\Facades\DB::transaction(attempts: 2, callback: function () {
    \App\Jobs\Tile::dispatch(6);
});
