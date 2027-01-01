<?php
namespace Demo\Base {
    abstract class Template
    {
        public function schedule()
        {
            self::dispatch();
            static::dispatch();
        }
    }

    trait SharedDispatch
    {
        public function replay()
        {
            self::dispatch();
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
        }
    }

    class Wrapper
    {
        public function makeHelper()
        {
            return new class {
                public function run()
                {
                    self::dispatch();
                    static::dispatch();
                }
            };
        }
    }
}
