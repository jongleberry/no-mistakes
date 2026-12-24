/// A comment, then annotations.
@Deprecated('use checkout')
/// Another comment.
@pragma('app:head')
library;

@Deprecated('soon')
import 'package:core/store.dart';

class Annotated {
  Store? store;
}
