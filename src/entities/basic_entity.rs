use std::any::Any;

use crate::entities::base_entity_OLD::EntityField;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BasicField {
    X,
    Y,
}

pub const ALL_BASIC_FIELDS: [BasicField; 2] = [
    BasicField::X,
    BasicField::Y,
];

impl EntityField for BasicField {
    fn offset(&self) -> usize {
        match self {
            BasicField::X => 0x30,
            BasicField::Y => 0x34,
        }
    }

    fn name(&self) -> &'static str 
    {
        match self {
            BasicField::Y => "Y",
            BasicField::X => "X",
        }
    }
    
    fn as_any(&self) -> &dyn Any { self }
}
