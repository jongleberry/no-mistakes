fn start(port: u16) {
    std::net::TcpListener::bind(("localhost", 0));
    UdpSocket::bind("127.0.0.1:0");
    TcpListener::bind(("localhost", port));
    Other::bind(("localhost", 0));
    // no-mistakes-disable-next-line no-raw-ephemeral-port
    TcpListener::bind(("localhost", 0));
    TcpListener::bind(address);
    TcpListener::bind();
    UdpSocket::bind("localhost:8080");
}
