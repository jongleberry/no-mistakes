interface Cost { int cost(int n); }
class Case {
    Case(int value) {
        if (value < 0) throw new IllegalArgumentException();
    }
    int price(int[] items) {
        int result = 0;
        for (int n : items) {
            switch (n) {
                case 1, 2: result++; break;
                case 3: result += 3; break;
                default: break;
            }
        }
        Runnable log = () -> { if (items.length > 0) System.out.println(items[0]); };
        Runnable quiet = () -> {};
        return result;
    }
}

class LocalScope {
    void outer(boolean flag) {
        class Local {
            int value = flag ? 1 : 0;
        }
        new Object() {
            int value = flag ? 1 : 0;
            { if (flag) value++; }
        };
    }

    @SuppressWarnings(true ? "unused" : "all")
    int annotated() {
        return 1;
    }
}

// café
