An aliased call already traces to Shop.Price, so an untraced qualified
call, capture or struct would silently drop out of the plan. Other.Price
and mentions of Shop.Price in comments and literals must stay separate.
