class Mode
{
    public bool Active() =>
#if DEBUG
        Check(1, enabled: true);
#else
        Check(2, enabled: false);
#endif

    bool Check(int level, bool enabled) => level > 0 && enabled;
}
