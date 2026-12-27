module Billing
  class Plan
    def self.route(rows, a, b)
      if a && b
        a = b
      elsif a || b
        a = 1
      end
      return 2 unless a
      unless b
        a ||= 1
        b &&= 2
      end
      for row in rows
        break if row
      end
      while a
        break
      end
      until b
        break
      end
      a -= 1 while a > 0
      b += 1 until b > 0
      value = (a and b) or b
      x = value ? 1 : 0
      case x
      when 1, 2 then return 1
      else x = 2
      end
      case rows
      in [x] if x then return x
      in [] unless b then return 0
      else return nil
      end
    rescue ArgumentError
      nil
    end

    def wrap(rows)
      f = ->(x) { x ? 1 : 0 }
      rows.map do |row|
        f.call(row) rescue nil
      end
      rows.map { |x| x if x }
    end
  end
end

class Settings
  def value(flag)
    flag ? 1 : 0
  end

  class << self
    def value(flag)
      flag ? 1 : 0
    end
  end
end

def choose(flag, a, b)
  class << (flag ? a : b)
  end
end

def install(flag, a, b)
  def (flag ? a : b).route
    42
  end
end

choose_class = ->(flag, a, b) do
  class Selected < (flag ? a : b)
  end
end
