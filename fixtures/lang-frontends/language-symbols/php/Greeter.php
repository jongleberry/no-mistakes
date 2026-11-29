<?php

namespace App;

$example = "
class Greeter {}
class PhpExampleOnly {}
";

$heredoc = <<<TXT
don't
class Greeter {}
TXT;
$nowdoc = <<<'TXT'
don't
class PhpExampleOnly {}
TXT;

class Greeter
{
}

class Unused
{
}
