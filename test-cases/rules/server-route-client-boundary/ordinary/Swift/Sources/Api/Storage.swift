import Foundation
// URLSession isn't in scope merely because its name appears in a comment.
func read(url: URL) {
    let contents = storage().data(from: url)
}
