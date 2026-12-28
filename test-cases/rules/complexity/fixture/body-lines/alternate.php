<?php
if ($feature) {
    class Item {
        public int $cost {
            get {
                return $this->cost ? 1 : 0;
            }
        }
    }
} else {
    class Item {
        public int $cost {
            get {
                return $this->cost ? 1 : 0;
            }
        }
    }
}
