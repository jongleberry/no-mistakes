<?php
function load($items, $object) {
    array_map($callback, $items);
    foreach ($items as $item) {
        $object->{selector()}($item);
    }
}
