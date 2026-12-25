macro_rules! visit_import_collector_tail {
    () => {
        fn visit_this_expression(&mut self, _: &oxc_ast::ast::ThisExpression) {
            if self.collect_value_flow {
                self.value_flow
                    .for_of
                    .receiver_callables
                    .extend(self.function_id_stack.iter().map(|(id, _)| *id));
            }
        }

        fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
            self.note_paired_object_read(identifier);
            self.note_scoped_handle_use(identifier);
            visit_identifier_reference_with_namespaces(self, identifier);
        }

        fn visit_ts_import_equals_declaration(
            &mut self,
            declaration: &oxc_ast::ast::TSImportEqualsDeclaration<'a>,
        ) {
            self.note_import_equals_require(declaration);
            self.note_import_equals_member(declaration);
            self.record_table_import_equals(declaration);
            walk::walk_ts_import_equals_declaration(self, declaration);
        }

        fn visit_object_expression(&mut self, object: &ObjectExpression<'a>) {
            record_object_spread_getters(self, object);
            walk::walk_object_expression(self, object);
        }

        fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
            let assignment = self
                .assignment_member
                .filter(|assignment| assignment.span == member.span);
            if assignment.is_some() {
                record_inline_accessor(self, &member.object, member.span.start, InvocationKind::Set, || {
                    Some(member.property.name.as_str().into())
                });
            }
            let reads_value = assignment.map_or(true, |assignment| assignment.reads_value);
            visit_static_member_expression_with_getters(self, member, reads_value);
        }

        fn visit_computed_member_expression(&mut self, member: &ComputedMemberExpression<'a>) {
            let assignment = self
                .assignment_member
                .filter(|assignment| assignment.span == member.span);
            if assignment.is_some() {
                record_inline_computed_accessor(self, member, InvocationKind::Set);
            }
            let reads_value = assignment.map_or(true, |assignment| assignment.reads_value);
            visit_computed_member_expression_with_getters(self, member, reads_value);
        }

        fn visit_ts_type_reference(&mut self, reference: &TSTypeReference<'a>) {
            visit_ts_type_reference_without_name_walk(self, reference);
        }

        fn visit_ts_type_query(&mut self, query: &oxc_ast::ast::TSTypeQuery<'a>) {
            self.walk_as_type_names(|collector| walk::walk_ts_type_query(collector, query));
        }

        fn visit_ts_qualified_name(&mut self, name: &TSQualifiedName<'a>) {
            visit_ts_qualified_name_with_reference(self, name);
        }

        fn visit_ts_indexed_access_type(
            &mut self,
            access: &oxc_ast::ast::TSIndexedAccessType<'a>,
        ) {
            visit_ts_indexed_access_type_with_reference(self, access);
        }

        fn visit_ts_class_implements(&mut self, implements: &oxc_ast::ast::TSClassImplements<'a>) {
            self.walk_as_type_names(|collector| {
                walk::walk_ts_class_implements(collector, implements)
            });
        }

        fn visit_ts_interface_heritage(
            &mut self,
            heritage: &oxc_ast::ast::TSInterfaceHeritage<'a>,
        ) {
            self.walk_as_type_names(|collector| {
                walk::walk_ts_interface_heritage(collector, heritage)
            });
        }

        fn visit_ts_type_parameter(&mut self, parameter: &TSTypeParameter<'a>) {
            visit_ts_type_parameter_without_name_walk(self, parameter);
        }

        fn visit_jsx_opening_element(&mut self, opening: &JSXOpeningElement<'a>) {
            visit_jsx_opening_element_with_value_reference(self, opening);
        }

        fn visit_jsx_closing_element(&mut self, closing: &oxc_ast::ast::JSXClosingElement<'a>) {
            self.note_jsx_member_head(&closing.name);
            walk::walk_jsx_closing_element(self, closing);
        }
    };
}
