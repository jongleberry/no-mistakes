class VisitsClientTest { fun test() = client.getForObject("/api/visits", String::class.java) }
