void publish(dynamic producer) {
  final result = "${producer.send('dart.template')}";
  final nestedExample = "${'producer.send("ghost.nested_template")'}";
  producer./* comment */send('dart.comment');
}
