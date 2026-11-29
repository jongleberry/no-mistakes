void publish() {
  final rawDirectory = r'C:\';
  producer.send("dart.after_raw_string");
  // producer.send("ghost.comment");
  final rawExample = r'producer.send("ghost.dart_raw")';
}
