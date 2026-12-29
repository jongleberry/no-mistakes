class Outer {
    Runnable task = new Runnable() {
        public void run() {
            if (ready && enabled) work();
        }
    };
    boolean ready, enabled;
    void work() {}
}
