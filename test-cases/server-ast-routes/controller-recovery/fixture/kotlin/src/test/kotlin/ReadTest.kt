class ReadTest { fun testCall() = client.getForObject("/visits/12", String::class.java) }
