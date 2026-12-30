<?php namespace Sample; class ProviderMock implements \Stringable { public function __toString(): string { return (string) Rate::N; } }
