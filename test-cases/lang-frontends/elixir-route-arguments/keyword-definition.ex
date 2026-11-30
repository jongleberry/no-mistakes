defmodule RouterMacros do
  defmacro routes(default \\ get("/head", HiddenController, :index)), do: (
    quote do
      get "/health", HealthController, :index
    end
  )
end
