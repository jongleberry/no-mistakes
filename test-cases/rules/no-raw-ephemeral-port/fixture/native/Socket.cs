var listener = new System.Net.Sockets.TcpListener(IPAddress.Loopback, 0);
var fixedPort = new TcpListener(IPAddress.Any, 8080);
var other = new Other(address, 0);
// no-mistakes-disable-next-line no-raw-ephemeral-port
var skipped = new TcpListener(IPAddress.Any, 0);
var named = new TcpListener(localaddr: IPAddress.Any, port: 8080);
var hex = new TcpListener(IPAddress.Any, 0x0);
var binary = new TcpListener(IPAddress.Any, 0b0_001);
