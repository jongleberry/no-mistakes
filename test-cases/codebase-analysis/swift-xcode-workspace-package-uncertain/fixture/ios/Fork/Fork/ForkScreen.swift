import IconSet
import Networking

struct ForkScreen {
    func title() -> String {
        Client().label()
    }
}
