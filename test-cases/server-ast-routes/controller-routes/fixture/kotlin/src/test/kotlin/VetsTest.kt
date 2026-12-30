class VetsTest { fun test() = client.getForObject("/clinic/vets.json", String::class.java) }
