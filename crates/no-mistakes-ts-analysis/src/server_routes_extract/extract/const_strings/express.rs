use super::{ConstStringScopes, ExpressPath, Expression, LocalValue};
use oxc_ast::ast::CallExpression;

impl ConstStringScopes {
    pub(in crate::server_routes_extract::extract) fn bind_awaited_import(
        &mut self,
        name: &str,
        key: String,
    ) {
        self.set(name, LocalValue::AwaitedImport(key));
    }

    pub(in crate::server_routes_extract::extract) fn import_key(&self, name: &str) -> Option<&str> {
        match self.lookup(name) {
            Some(LocalValue::AwaitedImport(key)) => Some(key),
            _ => None,
        }
    }

    fn set(&mut self, name: &str, value: LocalValue) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned(), value);
        }
    }

    pub(in crate::server_routes_extract::extract) fn required(&mut self, name: &str, source: &str) {
        self.set(name, LocalValue::Required(source.to_owned()));
    }

    pub(in crate::server_routes_extract::extract) fn module_source(
        &self,
        name: &str,
    ) -> Option<&str> {
        match self.lookup(name)? {
            LocalValue::Required(source) => Some(source),
            _ => None,
        }
    }

    pub(in crate::server_routes_extract::extract) fn factory(&mut self, name: &str, key: String) {
        self.set(name, LocalValue::Factory(key));
    }

    pub(in crate::server_routes_extract::extract) fn factory_key(&self, name: &str) -> String {
        match self.lookup(name) {
            Some(LocalValue::Factory(key) | LocalValue::AwaitedImport(key)) => key.clone(),
            _ => name.to_owned(),
        }
    }

    pub(in crate::server_routes_extract::extract) fn endpoint(
        &mut self,
        name: &str,
        owner: String,
        path: Vec<ExpressPath>,
    ) {
        self.set(name, LocalValue::Endpoint(owner, path));
    }

    pub(in crate::server_routes_extract::extract) fn saved_route(
        &self,
        name: &str,
    ) -> Option<(String, Vec<ExpressPath>)> {
        match self.lookup(name)? {
            LocalValue::Endpoint(owner, path) => Some((owner.clone(), path.clone())),
            _ => None,
        }
    }

    pub(in crate::server_routes_extract::extract) fn env_string(
        &self,
        call: &CallExpression<'_>,
    ) -> bool {
        let Expression::StaticMemberExpression(method) = &call.callee else {
            return false;
        };
        let Expression::StaticMemberExpression(key) = &method.object else {
            return false;
        };
        let Expression::StaticMemberExpression(env) = &key.object else {
            return false;
        };
        env.object.is_specific_id("process")
            && self.is_unbound("process")
            && env.property.name == "env"
            && matches!(
                method.property.name.as_str(),
                "trim" | "trimStart" | "trimEnd" | "toLowerCase" | "toUpperCase"
            )
    }
}
