@RequestMapping({"/known-alt", Paths.API})
class Alternative {
  @GetMapping("/items")
  void items() {}
}
