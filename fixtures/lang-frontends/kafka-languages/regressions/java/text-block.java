class Publisher {
    void publish(Producer producer, Object payload) {
        String example = """
            \"""
            new ProducerRecord<>("ghost.text_block", payload);
            """;
        producer.send(new ProducerRecord<>("java.after_text_block", payload));
    }
}
