using System;
namespace ReflectLib;
public class Loader {
    public Type? Find(string name) => Type.GetType(name);
}
