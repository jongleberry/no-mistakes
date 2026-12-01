<?php
function callbacks($items) {
    array_map(fn($item) => example\store::read_row($item), $items);
}
