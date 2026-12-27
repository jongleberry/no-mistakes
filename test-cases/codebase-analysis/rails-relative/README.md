# Relative Rails constants

Inside `module Admin`, the relative name `Billing::Price` resolves within
`Admin`. Leading `::` selects the top-level model instead.

A concern in the same namespace has its own autoload root. A subclass
inherits a nested constant from `Invoice` even when a top-level constant
shares its name.

The receipt reads a constant from an included module. The spaced spec
writes a qualified name with whitespace and a comment between segments.

The receipt models exercise separate includes, multiple arguments and a
prepend followed by an include. In the module body, `self::Price` should
reach the same model as the fully qualified name.
