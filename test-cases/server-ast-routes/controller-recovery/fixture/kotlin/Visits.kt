@RequestMapping(Paths.BASE)
class Visits {
    @GetMapping("/visits/{id:\\d+}")
    fun number() = Unit
    @RequestMapping(path = "/save", method = [Verbs.WRITE])
    fun save() = Unit
}
