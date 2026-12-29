<?php
namespace Demo\Base {
    abstract class Template
    {
        public function schedule()
        {
            static::dispatch();
        }
    }
}

namespace Demo\Jobs {
    use Demo\Base\Template;

    class FirstBatch extends Template
    {
        public function schedule()
        {
            SELF::dispatch();
        }
    }

    final class LastBatch extends FirstBatch
    {
        public function finish()
        {
            static::dispatch();
            $helper = new class {
                public function run() { self::dispatch(); }
            };
        }
    }
}
