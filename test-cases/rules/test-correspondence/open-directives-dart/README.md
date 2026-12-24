# Dart tests with a directive that leads nowhere

`cart_test.dart` can use `cart.dart` only through `all.dart`, which exports a
file that is not there, so the rule cannot judge it. `order_test.dart` has no
directive like that and does not use `order.dart`, which is a finding.
`store_test.dart` imports a missing file too, but it does use `store.dart`.
