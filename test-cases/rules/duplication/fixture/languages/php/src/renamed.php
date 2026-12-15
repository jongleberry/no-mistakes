<?php
function refundOrder($refund) {
    $key = $refund->id;
    $total = $refund->amount;
    if ($key === 0 || $total < 0) {
        throw new InvalidArgumentException("Invalid payment");
    }
    return $total;
}
