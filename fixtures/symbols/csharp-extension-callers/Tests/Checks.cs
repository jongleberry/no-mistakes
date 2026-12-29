class Checks
{
    int Run(int x) => x.Twice(1, 2);
    int FromProperty() => System.DateTime.Now.Day.Twice();
}
