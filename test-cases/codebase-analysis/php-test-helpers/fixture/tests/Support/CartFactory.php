<?php

namespace Tests\Support;

use App\Cart;

class CartFactory
{
    public static function make(): Cart
    {
        return new Cart();
    }
}
