use std::collections::{BTreeMap};
use crate::entities::base_entity::FieldType;

pub fn get_shared_fields() -> BTreeMap<&'static str, (FieldType, usize)>
{
    BTreeMap::from([
        ("vtable", (FieldType::Ptr, 0x0)),
        ("x", (FieldType::U32, 0x30)),
        ("y", (FieldType::U32, 0x34))
    ])
}

pub fn get_fish_fields() -> BTreeMap<&'static str, (FieldType, usize)>
{
    let mut map = get_shared_fields();
    
    map.extend([
        ("hunger", (FieldType::I32, 0x9C)),
        ("food_eaten", (FieldType::U32, 0x1A4)),
        ("level", (FieldType::U32, 0x1A0))
    ]);
    
    map
}

pub fn get_other_type_pet_fields() -> BTreeMap<&'static str, (FieldType, usize)>
{
    let mut map = get_shared_fields();
    
    map.extend([
        ("pet_type", (FieldType::PetType, 0x1C4))
    ]);
    
    map
}

pub fn get_fish_type_pet_fields() -> BTreeMap<&'static str, (FieldType, usize)>
{
    let mut map = get_shared_fields();

    map.extend([
        ("pet_type", (FieldType::PetType, 0x234))
    ]);

    map
}

pub fn get_alien_fields() -> BTreeMap<&'static str, (FieldType, usize)>
{
    let mut map = get_shared_fields();

    map.extend([
        ("alien_health", (FieldType::F64, 0x1F0))
    ]);

    map
}

pub fn get_pet_type_from_id(pet_type: u8) -> &'static str {
    match pet_type {
        0 => "Stinky",
        1 => "Niko",
        2 => "Itchy",
        3 => "Prego",
        4 => "Zorf",
        5 => "Clyde",
        6 => "Vert",
        7 => "Rufus",
        8 => "Meryl",
        9 => "Wadsworth",
        10 => "Seymour",
        0xb => "Shrapnel",
        0xc => "Gumbo",
        0xd => "Blip",
        0xe => "Rhubarb",
        0xf => "Nimbus",
        0x10 => "Amp",
        0x11 => "Gash",
        0x12 => "Angie",
        0x13 => "Presto",
        0x14 => "Brinkley",
        0x15 => "Nostradamus",
        0x16 => "Stanley",
        0x17 => "Walter",
        _ => "Unknown",
    }
}
