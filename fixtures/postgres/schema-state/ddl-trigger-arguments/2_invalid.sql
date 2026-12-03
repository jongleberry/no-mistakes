CREATE TRIGGER declaration_only BEFORE INSERT ON public.argument_examples
    EXECUTE FUNCTION public.record_argument(integer DEFAULT 1 + 2);
CREATE TRIGGER expression_only BEFORE INSERT ON public.argument_examples
    EXECUTE FUNCTION public.record_argument(length('short'));
CREATE TRIGGER signed_number BEFORE INSERT ON public.argument_examples
    EXECUTE FUNCTION public.record_argument(-1);
CREATE TRIGGER dangling_comma BEFORE INSERT ON public.argument_examples
    EXECUTE FUNCTION public.record_argument('short',);
CREATE TRIGGER retained BEFORE INSERT ON public.argument_examples
    EXECUTE FUNCTION public.record_argument();
CREATE TRIGGER missing_arguments BEFORE INSERT ON public.argument_examples
    EXECUTE FUNCTION public.record_argument;
CREATE TRIGGER missing_close BEFORE INSERT ON public.argument_examples
    EXECUTE FUNCTION public.record_argument('short';
