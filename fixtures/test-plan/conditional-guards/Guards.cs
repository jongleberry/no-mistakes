#if !(HELPER)
global using Alternate = Xunit.FactAttribute;
#elif true
global using Alternate = System.ObsoleteAttribute;
#endif
#if HELPER && EXTRA
global using Complex = Xunit.TheoryAttribute;
#endif
