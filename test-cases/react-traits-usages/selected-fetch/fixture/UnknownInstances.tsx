export function Choice(flag) {
  class A { render() { return fetch("/a"); } }
  class B { render() { return fetch("/b"); } }
  function choose() {
    if (flag) return A;
    return B;
  }
  const K = choose();
  return new K().render();
}

export function Computed(key) {
  class K { render() { return fetch("/computed"); } }
  return new K()[key]();
}

export function External(K) {
  const k = new K();
  return k.render();
}

export function Escaped(show) {
  class K { render() { return fetch("/escaped"); } }
  return show(new K());
}
