fun publish(producer: Producer, payload: String) {
    val result = "${producer.send(ProducerRecord("kotlin.interpolation", payload))}"
}
