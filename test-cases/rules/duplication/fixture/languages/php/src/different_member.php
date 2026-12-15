<?php
function auditOrder($order) {
    $id = $order->code;
    $amount = $order->balance;
    if ($id === 0 || $amount < 0) {
        throw new InvalidArgumentException("Invalid payment");
    }
    return $amount;
}
