class WriteTest { fun testCall() = client.postForObject("/save", null, String::class.java) }
