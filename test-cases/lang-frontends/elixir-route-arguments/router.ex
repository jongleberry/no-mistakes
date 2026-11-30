defmodule CommentedRouter do
  scope(
    # Public API prefix
    "/api"
  ) do
    get(
      "/health",
      # This comment is an extra node in the argument list.
      HealthController,
      :index
    )

    resources(
      "/teams",
      # The bare resource declaration still has two arguments.
      TeamController
    )
    resources(
      "/filtered",
      # Options still count as arguments.
      TeamController,
      only: [:show]
    )
  end
end
