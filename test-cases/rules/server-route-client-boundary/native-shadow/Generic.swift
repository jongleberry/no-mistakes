struct Routes {
    let router: Router<Ctx>
    init() { router = makeRouter() }
    func register(path: String) {
        router.get(path, use: handler)
    }
}
