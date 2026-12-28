<?php
class Price {
    public int $cost {
        get {
            $scale = function ($n) {
                // The assignment runs, the closure does not.
                return $n ? 2 : 1;
            };
            return $this->cost ? 1 : 0;
        }
        set => $value ? 1 : 0;
    }

    public function __construct(
        public int $rate = true ? 1 : 0 {
            get => $this->rate ? 1 : 0;
            set { $this->rate = $value ? 1 : 0; }
        }
    ) {}

    public int $limit = true ? 1 : 0;
}
interface Readable {
    public int $cost { get; }
}
