PATTERN = /don't/
example = "
class Greeter
end
class RubyExampleOnly
end
"

example = :"
class Greeter
end
"
example = %i[
class RubyExampleOnly
]

class Greeter
end

class Unused
end

example = "#{
  class Interpolated
  end
}"
