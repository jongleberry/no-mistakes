<?php
// no-mistakes-disable-file duplication: independent adapter
namespace Remote;
function total(array $prices): int {
    $sum = 0;
    foreach ($prices as $price) {
        $sum += $price;
    }
    return $sum;
}
