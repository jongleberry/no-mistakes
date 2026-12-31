@RequestMapping(Paths.API)
class RootOnly {
  @GetMapping
  fun root() = Unit
}
