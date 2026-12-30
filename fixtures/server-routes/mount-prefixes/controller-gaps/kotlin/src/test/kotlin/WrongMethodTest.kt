class WrongMethodTest { fun test() = client.postForObject("/api/visits", null, String::class.java) }
