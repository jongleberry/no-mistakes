#if HELPER
global using Verify = System.ObsoleteAttribute;
#else
global using Verify = Xunit.FactAttribute;
#endif
