import Foundation
class Button: NSObject {
    @objc func tapped() {}
    func press() {}
    var caption = ""
    func run(_ button: Button?) {
        button?.press()
        _ = \Button.caption
        _ = #selector(Button.tapped)
    }
}
struct Keys {
    var name = ""
    func spareKey() {}
    func read() -> KeyPath<Keys, String> { \.name }
}

let capturedValue = 1
let aliasOnly = 2
let labelOnly = 3
func makeClosure() -> () -> Int {
    _ = (labelOnly: 1, other: 2)
    return { [capturedValue, aliasOnly = 4] in 1 }
}
