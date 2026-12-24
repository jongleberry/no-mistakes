import Networking
import Theme

struct BrokenScreen {
    func title() -> String {
        Client().label()
    }
}
