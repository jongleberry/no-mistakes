<?php
namespace App;
trait Welcome {
    #[Route(['fr' => '/bonjour', 'en' => '/hello'])]
    public function welcome() {}
}
abstract class Base {
    #[Route(['en' => '/bye', 'fr' => '/salut'])]
    public function goodbye() {}
}
#[Route(['en' => '/en', 'fr' => '/fr'])]
class Greeting extends Base {
    use Welcome;

    #[Route('/common')]
    public function common() {}

    #[Route(['en' => '/only'])]
    public function missingPath() {}

    #[Route(['en' => '/one', 'fr' => '/two', 'de' => '/three'])]
    public function missingPrefix() {}
}
#[Route('/all')]
class Shared {
    #[Route(['en' => '/east', 'fr' => '/west'])]
    public function show() {}
}
