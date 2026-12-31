@RequestMapping(["/known-alt", Paths.API])
class Alternative {
  @GetMapping("/items")
  fun items() = Unit
}
