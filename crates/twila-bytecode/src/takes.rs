//! How many values an op takes off the stack, for what runs or compiles code
//! without the VM's own loop: closures over lists, and the release generator.

use crate::Op;

impl Op {
    /// How many values the op takes off the stack, or `None` for one that
    /// waits, loops, draws or moves between screens.
    pub fn takes(self) -> Option<usize> {
        Some(match self {
            Op::Unit
            | Op::Missing
            | Op::None
            | Op::Bool(_)
            | Op::Int(_)
            | Op::Float(_)
            | Op::Str(_)
            | Op::Color(_)
            | Op::Token(_)
            | Op::KeyPath(_)
            | Op::Load(_)
            | Op::LoadBox(_)
            | Op::Take(_)
            | Op::Dup
            | Op::Swap
            | Op::FnRef(_)
            | Op::BuiltinFn(..)
            | Op::Global(_)
            | Op::Const(_)
            | Op::App
            | Op::Jump(_)
            | Op::Trap(_) => 0,
            Op::Store(_)
            | Op::StoreBox(_)
            | Op::NewBox(_)
            | Op::Pop
            | Op::Deref
            | Op::Bound(_)
            | Op::Member(_)
            | Op::UiParam(_)
            | Op::Field(_)
            | Op::OptField(_)
            | Op::MatchText(_)
            | Op::BindMember(_)
            | Op::BindField(_)
            | Op::BindValue
            | Op::Unary(_)
            | Op::JumpIfFalse(_)
            | Op::JumpIfNone(_)
            | Op::JumpIfSome(_)
            | Op::IsCase(_)
            | Op::IsToken(_)
            | Op::CaseField(_)
            | Op::Return
            | Op::Try
            | Op::CatchJump(_) => 1,
            Op::SetMember(_)
            | Op::SetField(_)
            | Op::Index
            | Op::SetBinding
            | Op::BindIndex
            | Op::Binary(_)
            | Op::Range(_)
            | Op::Point => 2,
            Op::SetIndex => 3,
            Op::Call(_, n)
            | Op::CallMethod(_, n)
            | Op::CallBuiltin(_, _, n)
            | Op::Ctor(_, n)
            | Op::Case(_, _, n)
            | Op::Concat(n)
            | Op::Closure(_, n)
            | Op::Fail(n) => n as usize,
            Op::SetAt(_, n) | Op::MutateAt(_, _, n) => n as usize,
            Op::CallValue(n) | Op::Mutate(_, n) => n as usize + 1,
            Op::List(n) => n as usize,
            Op::Map(n) => 2 * n as usize,
            _ => return None,
        })
    }
}
