struct Mailer {
    func send(to address: String) {}
}

func approved(mailer: Mailer) {
    // no-mistakes-disable-next-line forbidden-calls
    mailer.send(to: "approved")
    mailer.send(to: "legacy") // no-mistakes-disable-line forbidden-calls
}
