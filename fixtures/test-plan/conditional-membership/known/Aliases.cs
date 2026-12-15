#if HELPER
global using Verify = System.ObsoleteAttribute;
#else
global using Verify = Xunit.FactAttribute;
#endif
#if NET8_0_OR_GREATER
global using Compatible = Xunit.FactAttribute;
#endif
