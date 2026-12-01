scope "/api" do
# This comment is outside the body's indentation.
  get "/ready", ReadyController, :show
get "/dedented", HiddenController, :index
