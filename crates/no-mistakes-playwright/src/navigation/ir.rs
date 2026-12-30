pub(super) type ExprId = u32;
mod sort;
pub(super) type FunctionId = u32;
pub(super) type ClassId = u32;
pub(super) type VariableId = u32;

/// The expression every unmodelled form lowers to.
pub(super) const UNKNOWN: ExprId = 0;
/// The function that holds a module's top-level code.
pub(super) const MODULE: FunctionId = 0;

/// Value graph of one file (statements keep no order); texts and lists share
/// buffers to avoid per-item allocations across thousands of files.
#[derive(Debug, Default)]
pub struct FileNavigation {
    characters: String,
    /// Where each text ends in `characters`. It starts where the last one ends.
    text_ends: Vec<u32>,
    lists: Vec<ExprId>,
    properties: Vec<(Key, ExprId)>,
    pub(super) expressions: Vec<Expr>,
    /// How many parameters each function declares, and its rest parameter.
    pub(super) functions: Vec<(u32, Option<ExprId>)>,
    /// Calls, constructions, member writes, and destructured member reads of
    /// each function, sorted by it.
    pub(super) effects: Vec<(FunctionId, ExprId)>,
    /// What each function returns, sorted by function.
    pub(super) returns: Vec<(FunctionId, ExprId)>,
    pub(super) classes: Vec<Class>,
    /// Each value a variable can hold, sorted by variable.
    pub(super) definitions: Vec<(VariableId, ExprId)>,
    /// The variables that no function owns, in order.
    pub(super) module_variables: Vec<VariableId>,
    /// The class or type a declaration names, for a value nothing else proves.
    pub(super) variable_types: Vec<(VariableId, ExprId)>,
    pub(super) has_goto: bool,
    /// Callee spellings survive binding resolution for project-specific helper names.
    pub(super) callees: Vec<(ExprId, Text)>,
    /// The line of each potential navigation, sorted by call.
    pub(super) lines: Vec<(ExprId, u32)>,
    pub(super) exports: Vec<(Text, ExprId)>,
    pub(super) star_exports: Vec<Text>,
    /// The value of `module.exports = ...` or `export = ...`.
    pub(super) commonjs: Option<ExprId>,
    pub(super) side_effect_imports: Vec<Text>,
}

/// A text of one file. Another file numbers the same text differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Text(pub u32);

impl Text {
    /// The member name that stands for a computed key. Every file has it first.
    pub(super) const ANY_MEMBER: Self = Self(0);
}

/// A run of entries in one of the file's shared buffers.
#[derive(Clone, Copy, Debug)]
pub(super) struct List {
    pub(super) start: u32,
    pub(super) end: u32,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Expr {
    Unknown,
    Undefined,
    Text(Text),
    Concat(List),
    Variable(VariableId),
    /// A name that no scope of the file declares.
    Global(Text),
    /// `import { name } from 'module'`.
    Import(Text, Text),
    /// `import * as name from 'module'`.
    Namespace(Text),
    Object(List),
    Array(List),
    /// The array a rest parameter collects.
    Rest,
    /// `...value` in a call or an array.
    Spread(ExprId),
    /// The items a `for...of` loop reads.
    Elements(ExprId),
    Function(FunctionId),
    Class(ClassId),
    New(ExprId, List),
    Call(ExprId, List),
    Member(ExprId, Text),
    Index(ExprId, ExprId),
    This(FunctionId),
    /// `super` as a receiver, with the function that binds `this`.
    Super(ClassId, FunctionId),
    Union(List),
    /// `a || b`, `a && b` or `a ?? b`.
    Logical(oxc_syntax::operator::LogicalOperator, ExprId, ExprId),
    /// The default of a parameter or a destructured name replaces `undefined`.
    Default(ExprId, ExprId),
    Parameter(FunctionId, u32),
    /// `value as Type`.
    Typed(ExprId, ExprId),
    /// `object.name = value`.
    Assign(ExprId, Text, ExprId),
    FixturePageWrite(ExprId),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Key {
    Named(Text),
    Getter(Text),
    Setter(Text),
    Computed,
    Spread,
}

#[derive(Debug, Default)]
pub(super) struct Class {
    pub heritage: Option<ExprId>,
    /// Whether a function creates the class.
    pub nested: bool,
    pub constructor: Option<FunctionId>,
    /// Holds the instance field initializers.
    pub instance: FunctionId,
    /// Holds the static field initializers and static blocks.
    pub statics: FunctionId,
    pub members: Vec<Member>,
    /// Field name, declared type and whether the field is optional.
    pub field_types: Vec<(Text, ExprId, bool)>,
}

#[derive(Debug)]
pub(super) struct Member {
    pub name: Text,
    pub function: FunctionId,
    pub is_static: bool,
    pub kind: MemberKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MemberKind {
    Method,
    Getter,
    Setter,
}

impl FileNavigation {
    pub fn has_goto(&self) -> bool {
        self.has_goto
    }

    pub(super) fn text(&self, text: Text) -> &str {
        sort::text_at(&self.characters, &self.text_ends, text)
    }

    pub(super) fn text_count(&self) -> usize {
        self.text_ends.len()
    }

    pub(super) fn push_text(&mut self, text: &str) -> Text {
        self.characters.push_str(text);
        self.text_ends.push(self.characters.len() as u32);
        Text(self.text_ends.len() as u32 - 1)
    }

    pub(super) fn list(&self, list: List) -> &[ExprId] {
        &self.lists[list.start as usize..list.end as usize]
    }

    pub(super) fn push_list(&mut self, items: impl IntoIterator<Item = ExprId>) -> List {
        sort::push_all(&mut self.lists, items)
    }

    pub(super) fn properties(&self, list: List) -> &[(Key, ExprId)] {
        &self.properties[list.start as usize..list.end as usize]
    }

    pub(super) fn push_properties(
        &mut self,
        items: impl IntoIterator<Item = (Key, ExprId)>,
    ) -> List {
        let list = sort::push_all(&mut self.properties, items);
        sort::properties(
            &self.characters,
            &self.text_ends,
            &mut self.properties[list.start as usize..list.end as usize],
        );
        list
    }
}

/// The entries of one owner in a list that is sorted by owner.
pub(super) fn entries(
    list: &[(u32, u32)],
    owner: u32,
) -> impl ExactSizeIterator<Item = u32> + Clone + '_ {
    let rest = &list[list.partition_point(|(id, _)| *id < owner)..];
    rest[..rest.partition_point(|(id, _)| *id == owner)]
        .iter()
        .map(|(_, entry)| *entry)
}
