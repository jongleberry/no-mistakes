import Networking

struct BrokenScreen {
    func title() -> String {
        Client().label()
    }
}
