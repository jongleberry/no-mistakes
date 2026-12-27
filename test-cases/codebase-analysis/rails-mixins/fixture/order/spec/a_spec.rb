class Statement; include Billing; end
class Child < Parent; end
class Extended; extend Billing; end
class Evaluated; end
Evaluated.class_eval { include Billing }
