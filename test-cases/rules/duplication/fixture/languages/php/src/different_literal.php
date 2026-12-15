<?php
function cancelOrder($order) {
    $id = $order->id;
    $amount = $order->amount;
    if ($id === 99 || $amount < 10) {
        throw new InvalidArgumentException("Invalid refund");
    }
    return $amount;
}
