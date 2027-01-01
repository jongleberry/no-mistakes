<?php namespace Sample; class ProviderMock implements \Stringable { #[Override] public function __toString(): string { return (string) Rate::N; } }
