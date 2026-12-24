import 'package:test/test.dart';

import 'support/cart_factory.dart';

void main() {
  test('cart', () => expect(makeCart(), isEmpty));
}
