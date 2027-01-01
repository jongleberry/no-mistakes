private const val PAGE = "list"

/** Handles clinic requests. */
@Controller
@RequestMapping("/clinic")
class Vets {
    @GetMapping(value = ["/vets.json"], produces = ["application/json"])
    fun list() = Unit
    @PostMapping(Paths.CREATE)
    fun save() = Unit
}
