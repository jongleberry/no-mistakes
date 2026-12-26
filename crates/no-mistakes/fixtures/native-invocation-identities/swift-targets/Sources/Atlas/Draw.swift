import Ink

func paint(done: Finish) {}
func paint(other: (Int) -> Void) {}
func mural() { paint {} }
func shade(done: Finish?) {}
func shade(other: (Int) -> Void) {}
func border() { shade {} }
func rinse(done: Finish?) {}
func dry(done: Finish) {}
func mix(done: Tint) {}
func render(name: String) {
    _ = name.gloss()
    name.rotateInk()
    dry {}
    rinse {}
    mix {}
}
struct Easel {
    static func draw() {}
    func draw() {}
    func sketch() { self.draw() }
    static func trace() { self.draw() }
}

#if CHECK_INACCESSIBLE
func hidden(name: String) { name.secret() }
#endif
