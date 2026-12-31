@RequestMapping("${api.prefix}")
class Bins {
  @GetMapping("/bins")
  void list() {}

  @GetMapping
  void root() {}
}

@RequestMapping("/known")
class Known {
  @GetMapping("/status")
  void status() {}
}

class Plain {
  @GetMapping("/plain")
  void plain() {}
}

@FeignClient(name = "bins")
@RequestMapping(Paths.CLIENT)
interface BinsClient {
  @GetMapping("/client-bins")
  Object listClient();
}
