<?php

// Café orders.
function publish($producer)
{
    $producer->newTopic("orders.created");
}
