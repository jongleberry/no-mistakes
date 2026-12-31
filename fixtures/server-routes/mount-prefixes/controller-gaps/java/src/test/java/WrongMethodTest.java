class WrongMethodTest { void test() { client.postForObject("/api/bins", null, String.class); } }
