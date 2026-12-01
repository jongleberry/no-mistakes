defmodule MyAppWeb.Router do
  def get("/definition-verb", DefinitionController, :index), do: :ok
  defp resources("/definition-resources", DefinitionController), do: :ok
  defmacro post("/macro-head", DefinitionController, :create) do
    get "/definition-body", DefinitionController, :index
  end
  defmacrop resources("/private-macro-head", DefinitionController) do
    :ok
  end

  resources "/users", UserController do
    resources "/posts", PostController
    get "/profile", UserController, :profile
  end

  get(
    "/health",
    HealthController,
    :index
  )

  scope "/api" do
    resources "/orgs", OrgController, only: [:show] do
      resources "/teams", TeamController
      scope "/admin" do
        get "/audit", AuditController, :index
      end
    end

    get "/after-nested", UserController, :index
  end

  resources "/inline", InlineController, do: get("/hidden", InlineController, :hidden)
  resources(
    "/projects",
    ProjectController
  ) do
    resources "/tasks", TaskController
  end
  get "/after-inline", InlineController, :index
end
