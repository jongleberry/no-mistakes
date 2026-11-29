class Publisher {
    void publish(Producer producer, Consumer consumer, Object payload) {
        String example = """
            \"""
            new ProducerRecord<>("ghost.text_block", payload);
            """;
        producer.send(new ProducerRecord<>("java.after_text_block", payload));
        consumer.subscribe(List.of/* topics */("java.comment_factory"));
        consumer.subscribe(Arrays./* factory */asList("java.comment_qualifier"));
    }
}
