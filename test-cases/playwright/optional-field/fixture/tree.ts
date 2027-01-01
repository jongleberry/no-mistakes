// Opaque code can call each method on every leaf. Each field initializer
// runs in its parent's instance, producing 14 * 16 independent leaves.
class Leaf {
  a() {}
  b() {}
  c() {}
  d() {}
  e() {}
  f() {}
  g() {}
  h() {}
  i() {}
  j() {}
  k() {}
  l() {}
  m() {}
  n() {}
  o() {}
  p() {}
  q() {}
  r() {}
  s() {}
  t() {}
}

class Branch {
  a = new Leaf();
  b = new Leaf();
  c = new Leaf();
  d = new Leaf();
  e = new Leaf();
  f = new Leaf();
  g = new Leaf();
  h = new Leaf();
  i = new Leaf();
  j = new Leaf();
  k = new Leaf();
  l = new Leaf();
  m = new Leaf();
  n = new Leaf();
  o = new Leaf();
  p = new Leaf();
}

export class Tree {
  a = new Branch();
  b = new Branch();
  c = new Branch();
  d = new Branch();
  e = new Branch();
  f = new Branch();
  g = new Branch();
  h = new Branch();
  i = new Branch();
  j = new Branch();
  k = new Branch();
  l = new Branch();
  m = new Branch();
  n = new Branch();
}
