class External; end
External.class_eval { prepend Billing unless disabled }
class External; Rate; end
