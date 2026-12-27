<?php namespace Client;
USE App\FOO AS LocalFoo;
Use App\Bar;
USE FUNCTION App\Caller;
USE CONST App\Lower;
class Imports {
    function run(LocalFoo $foo, Bar $bar) {
        SELF::work();
        STATIC::work();
    }
}
