@RequestMapping("/shop")
class Bins {
    @RequestMapping(path = "/bins", method = RequestMethod.POST, consumes = "application/json", headers = {"X-Bin"})
    void create() {}
    @RequestMapping(value = "/bins", method = {GET, HEAD}, params = "ready")
    void list() {}
    @RequestMapping(path = "/unknown", method = Methods.WRITE)
    void unknown() {}
}
