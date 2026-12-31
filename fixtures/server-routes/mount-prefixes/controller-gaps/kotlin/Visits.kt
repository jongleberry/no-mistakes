@RequestMapping(Paths.API)
class Visits {
  @GetMapping("/visits")
  fun list() = Unit

  @GetMapping
  fun root() = Unit
}

@RequestMapping("/known")
class KnownVisits {
  @GetMapping("/status")
  fun status() = Unit
}

class PlainVisits {
  @GetMapping("/plain-kotlin")
  fun plain() = Unit
}
