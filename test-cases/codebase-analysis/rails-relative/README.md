# Relative Rails constants

Inside `module Admin`, the relative name `Billing::Price` resolves within
`Admin`. Leading `::` selects the top-level model instead.

A concern in the same namespace has its own autoload root. A subclass
inherits a nested constant from `Invoice` even when a top-level constant
shares its name.
