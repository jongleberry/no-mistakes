import Alamofire
import Catalog
import Checkout

struct ShopScreen {
    func title() -> String {
        Product().label() + Cart().label()
    }
}
