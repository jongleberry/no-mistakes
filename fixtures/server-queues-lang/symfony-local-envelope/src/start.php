<?php
namespace App;
use Symfony\Component\Messenger\Envelope;
function publish($bus) {
    $work = new Work();
    $envelope = new Envelope($work);
    $bus->dispatch($envelope->with(new Stamp()));
    $packet = Envelope::wrap(new Missing());
    $out = $packet->with(new Stamp());
    $bus->dispatch($out);
}
