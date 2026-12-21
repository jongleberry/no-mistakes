using CoreLib;
using NoFriendLib;

namespace CoreLib.Tests;

public class Tests
{
    public void Check()
    {
        _ = new FriendReachableInternal();
        _ = new NonFriendInternal();
    }
}
