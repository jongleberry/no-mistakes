<?php
function load($items) {
    foreach ($items as $item) {
        \example\store\read_row($item);
    }
}
