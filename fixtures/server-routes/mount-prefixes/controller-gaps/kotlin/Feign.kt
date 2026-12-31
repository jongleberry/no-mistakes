@FeignClient(name = "visits")
@RequestMapping(Paths.CLIENT)
interface VisitsClient {
  @GetMapping("/client-visits")
  fun listClient(): Any
}
