package demo;

import static util.Helpers.lookup;

@Marker
class A {
    void run(java.util.List<String> items) {
        Outer$Inner.field.call();
        items.get(0).name.length();
        Registry.lookup(items);
        lookup(items);
        Nested.Type local = null;
        java.util.Map.Entry<String, String> entry = null;
    }
}
