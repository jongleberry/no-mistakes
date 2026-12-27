def normalize(rows)
  score = ->(x) { x && x.positive? ? 1 : 0 }
  rows.map { |x| score.call(x) }
end
