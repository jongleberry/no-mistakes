class KnownClientTest { fun test() = client.getForObject("/known/status", String::class.java) }
