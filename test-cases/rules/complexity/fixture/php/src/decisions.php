<?php
abstract class Service {
    abstract public function missing();
    public function route($rows, $a, $b) {
        if ($a && $b) return $a;
        elseif ($a || $b) return $b;
        foreach ($rows as $row) {
            $row ??= 0;
        }
        for ($i = 0; $i < 1; $i++) {}
        do { $a--; } while ($a);
        while ($b) { $b--; }
        try {
            switch ($a) {
                case 1: return $b ?? 0;
                default: break;
            }
        } catch (Throwable $e) { return -1; }
        $f = fn($v) => $v ? 1 : 2;
        $g = function ($v) { if ($v) return 1; };
        $x = ($a and $b) or $a;
        return match ($x) {1, 2 => 1, default => 0};
    }
}

function simple($value = true ? 1 : 0) { return $value; }

function makeService() {
    return new class {
        public const VALUE = true ? 1 : 0;
        public $value = false ? 2 : 3;
    };
}

function makeStatus() {
    enum Status: int { case Ready = true ? 1 : 2; }
    return Status::Ready;
}

// café
