public struct CoreModel {}

package macro myMacro() = #externalMacro(module: "Macros", type: "MyMacro")
