let listener = bootstrap.bind(host: "localhost", port: 0)
let fixedPort = bootstrap.bind(host: "localhost", port: 8080)
let other = bootstrap.bind(index: 0)
// no-mistakes-disable-next-line no-raw-ephemeral-port
let skipped = bootstrap.bind(host: "localhost", port: 0)
let otherCall = service.connect(host: "localhost", port: 0)
let differentLabels = bootstrap.bind(index: 1, port: 0)
let binary = bootstrap.bind(host: "localhost", port: 0b0_000)
let hex = bootstrap.bind(host: "localhost", port: 0x10)
