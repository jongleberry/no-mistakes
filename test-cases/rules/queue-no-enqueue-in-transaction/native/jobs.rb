ActiveRecord::Base.transaction do
  TileWorker.perform_async(1)
  TileJob.perform_later(2)
  Fake.perform_async(3)
  after_commit { TileJob.perform_later(4) }
end
TileWorker.perform_async(5)
ActiveRecord::Base.transaction(:other) { TileJob.perform_later(6) }
ActiveRecord::Base.transaction { worker.perform_async(7) }
ActiveRecord::Base.transaction(requires_new: true) do
  TileWorker.perform_async(8)
end
