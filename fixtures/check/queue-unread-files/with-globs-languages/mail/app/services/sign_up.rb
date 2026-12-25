class SignUp
  def call(user_id)
    WelcomeWorker.perform_async(user_id)
  end
end
