class ComplexityLines
{
    // no-mistakes-disable-next-line complexity -- branchy dispatch
    public int NextLine(int code) => code > 10 ? 1 : 0;

    public string Inline(bool active) => active ? "on" : "off"; // no-mistakes-disable-line complexity -- inline branch

    public double Reported(double value) => value < 0 ? -value : value;
}
