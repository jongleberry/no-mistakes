public class Mail
{
    public void Send()
    {
        // no-mistakes-disable-next-line forbidden-calls
        Deliver();
    }

    private void Deliver() {}
}
