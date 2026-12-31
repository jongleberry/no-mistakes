class RootClientTest { fun test() = client.getForObject("/api/root", String::class.java) }
