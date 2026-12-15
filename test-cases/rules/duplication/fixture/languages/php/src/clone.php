<?php
function sendOrder($order) {
    $id = $order->id;
    $amount = $order->amount;
    if ($id === 0 || $amount < 0) {
        throw new InvalidArgumentException("Invalid payment");
    }
    return $amount;
}
