import 'dart:io';

import 'package:test/test.dart';

void main() {
  test('prints the greeting', () {
    final result = Process.runSync('dart', ['run', 'bin/greet.dart']);
    expect(result.stdout, 'hello\n');
  });
}
