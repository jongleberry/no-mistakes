@_exported public import Core
@preconcurrency import struct Core.CoreModel
import `CLib`

/* outer comment
   /* nested comment with import FakeNested */
   still commented
*/
let rawText = #"import FakeRaw"#
let multiText = """
import FakeMulti
"""
let liveEndpoint = Endpoint(path: "/api/v1/live")
/* /*
let deadEndpoint = Endpoint(path: "/api/v1/commented-nested")
*/ */
let rawEndpoint = #"Endpoint(path: "/api/v1/raw-fake")"#

public func runApp() {
    let _ = CoreModel()
    #myMacro()
}
