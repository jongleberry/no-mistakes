@RequestMapping(Paths.BASE)
class Numbers {
    @GetMapping("/re/{id:\\d+}")
    void number() {}
    @RequestMapping(method = Verbs.WRITE, path = "/write")
    void write() {}
}
