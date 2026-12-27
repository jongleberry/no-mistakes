class Owner < Parent; Target.class_eval { include ::Billing }; end
class Parent::Target; def self.read; Rate; end; end
