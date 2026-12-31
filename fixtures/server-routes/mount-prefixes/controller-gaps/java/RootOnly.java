@RequestMapping(Paths.API)
class RootOnly {
  @GetMapping
  void root() {}
}
