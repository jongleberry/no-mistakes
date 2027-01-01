<?php
namespace App;
final class Work {}
function publish($bus): void {
    $bus->dispatch(new Work());
}
