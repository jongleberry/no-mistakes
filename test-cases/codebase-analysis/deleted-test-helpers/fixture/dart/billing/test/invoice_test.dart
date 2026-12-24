import 'package:test/test.dart';

import '../../shop/test/support/cart_factory.dart';

void main() {
  test('invoice', () => expect(makeCart().length, 0));
}
