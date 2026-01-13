use core::fmt;
use std::collections::BTreeMap;

use crate::{
    entities::entity_fields::{
        get_alien_fields, get_fish_fields, get_fish_type_pet_fields, get_other_type_pet_fields,
        get_pet_type_from_id, get_shared_fields,
    },
    pointer_utility::{CppVector, resolve_pointer_chain},
    render_gui::{OVERLAY_STATE, OverlayBox, OverlayLabel},
};

/// Returns a list of pointer chains for accessing entity lists in Insaniquarium's memory.
pub fn get_all_entity_list_pointer_chains() -> &'static [[usize; 3]; 25] {
    static CHAINS: [[usize; 3]; 25] = [
        [0x730, 0xA0, 0x4],
        [0x730, 0xA4, 0x4],
        [0x730, 0xD4, 0x4],
        [0x730, 0xCC, 0x4],
        [0x730, 0xD0, 0x4],
        [0x730, 0xC4, 0x4],
        [0x730, 0xC0, 0x4],
        [0x730, 0xB0, 0x4],
        [0x730, 0xB4, 0x4],
        [0x730, 0xBC, 0x4],
        [0x730, 0xB8, 0x4],
        [0x730, 0xF4, 0x4],
        [0x730, 0xE8, 0x4],
        [0x730, 0xA8, 0x4],
        [0x730, 0xEC, 0x4],
        [0x730, 0x9C, 0x4],
        [0x730, 0x98, 0x4],
        [0x730, 0xAC, 0x4],
        [0x730, 0xC8, 0x4],
        [0x730, 0xDC, 0x4],
        [0x730, 0xE0, 0x4],
        [0x730, 0xE4, 0x4],
        [0x730, 0xD8, 0x4],
        [0x730, 0xF0, 0x4],
        [0x730, 0xF8, 0x4],
    ];
    &CHAINS
}

pub type FlatMap = BTreeMap<String, f64>;

/// Represents an entity in the game with its base address, name, and fields.
#[derive(Clone)]
pub struct Entity {
    pub base_address: *const u8,
    pub name: &'static str,
    pub fields: BTreeMap<&'static str, (FieldType, usize)>,
}

impl Entity {
    pub unsafe fn new(
        base_address: *const u8,
        name: &'static str,
        fields: BTreeMap<&'static str, (FieldType, usize)>,
    ) -> Self {
        Self {
            base_address,
            name,
            fields,
        }
    }

    pub fn serialize(&self) -> FlatMap {
        let mut map = FlatMap::new();

        for (&field_name, (_field_type, _offset)) in &self.fields {
            let value = self
                .get_field_value(field_name)
                .expect("Could not get field value!")
                .get_f64();

            let key = format!(
                "{}|0x{:X}|{}",
                self.name, self.base_address as usize, field_name
            );
            map.insert(key, value);
        }

        map
    }

    pub fn get_field_value(&self, field_name: &str) -> Result<FieldValue, String> {
        let (field_type, offset) = self
            .fields
            .get(field_name)
            .ok_or_else(|| format!("Field '{}' not found", field_name))?;

        unsafe {
            Ok(match field_type {
                FieldType::U8 => FieldValue::U8(*(self.base_address.add(*offset) as *const u8)),
                FieldType::F32 => FieldValue::F32(*(self.base_address.add(*offset) as *const f32)),
                FieldType::F64 => FieldValue::F64(*(self.base_address.add(*offset) as *const f64)),
                FieldType::U32 => FieldValue::U32(*(self.base_address.add(*offset) as *const u32)),
                FieldType::I32 => FieldValue::I32(*(self.base_address.add(*offset) as *const i32)),
                FieldType::Ptr => {
                    FieldValue::Ptr(*(self.base_address.add(*offset) as *const *const u8))
                }
                FieldType::PetType => {
                    FieldValue::PetType(*(self.base_address.add(*offset) as *const u8))
                }
            })
        }
    }

    pub fn draw_debug_gui(&self) -> Result<(), String> {
        let mut state = OVERLAY_STATE
            .get()
            .ok_or("Overlay state not initialized")?
            .lock()
            .map_err(|_| "Failed to lock overlay state")?;

        let x = self.get_field_value("x")?.get_u32() as f32 + 30.0;
        let y = self.get_field_value("y")?.get_u32() as f32 + 50.0;

        state.boxes.push(OverlayBox {
            x,
            y,
            width: 40.0,
            height: 40.0,
        });

        let label = if self.fields.contains_key("pet_type") {
            let pet_name = self.get_field_value("pet_type")?;
            format!("{} [{:?}]", self.name, pet_name)
        } else {
            self.name.to_string()
        };

        state.labels.push(OverlayLabel {
            x: x - 25.0,
            y: y - 45.0,
            text: label,
        });

        Ok(())
    }
}

/// Represents a collection of entities loaded from a pointer chain.
pub struct EntityList {
    pub entities: Vec<Entity>,
}

impl EntityList {
    pub unsafe fn new(pointer_chain: &[usize]) -> Result<Self, String> {
        unsafe {
            let base_address =
                resolve_pointer_chain(pointer_chain).ok_or("Failed to resolve pointer chain")?;
            let cpp_vector = &*(base_address as *const CppVector);

            if cpp_vector.first.is_null() || cpp_vector.last.is_null() || cpp_vector.end.is_null() {
                return Err("Invalid CppVector pointers".to_string());
            }

            let first_entity = *(cpp_vector.first as *const usize);
            let vtable_address = *(first_entity as *const usize);
            let name =
                Self::get_classname_from_vtable(vtable_address).ok_or("Unknown vtable address")?;
            let fields = Self::get_fields_from_vtable(vtable_address);

            let vector_size = ((cpp_vector.last as usize) - (cpp_vector.first as usize))
                / std::mem::size_of::<*const u8>();

            if vector_size == 0 {
                return Err("Empty entity vector".to_string());
            }

            let entities = (0..vector_size)
                .map(|i| {
                    Entity::new(
                        *(cpp_vector.first as *const *const u8).add(i),
                        name,
                        fields.clone(),
                    )
                })
                .collect();

            Ok(Self { entities })
        }
    }

    pub fn draw_debug_gui_all(&self) -> Result<(), String> {
        for entity in &self.entities {
            entity.draw_debug_gui()?;
        }
        Ok(())
    }

    fn get_classname_from_vtable(vtable_address: usize) -> Option<&'static str> {
        match vtable_address {
            0x0059740C => Some("Sexy::Alien"),
            0x005988b4 => Some("Sexy::BallFish"),
            0x00598A24 => Some("Sexy::BiFish"),
            0x00598B94 => Some("Sexy::Bilaterus"),
            0x0059757C => Some("Sexy::BilaterusBone"),
            0x005976CC => Some("Sexy::BilaterusHead"),
            0x00597814 => Some("Sexy::Breeder"),
            0x00597964 => Some("Sexy::Coin"),
            0x00597AAC => Some("Sexy::DeadAlien"),
            0x00597BFC => Some("Sexy::DeadFish"),
            0x00597D54 => Some("Sexy::Fish"),
            0x0059817C => Some("Sexy::Food"),
            0x00597EC4 => Some("Sexy::FishTypePet"),
            0x005982C4 => Some("Sexy::Gekko"),
            0x0059698C => Some("Sexy::Grubber"),
            0x00596AD4 => Some("Sexy::Larva"),
            0x00596C1C => Some("Sexy::Missle"),
            0x0059843C => Some("Sexy::Oscar"),
            0x00596D74 => Some("Sexy::OtherTypePet"),
            0x00596EE4 => Some("Sexy::Penta"),
            0x0059702C => Some("Sexy::Shadow"),
            0x00597174 => Some("Sexy::Shot"),
            0x005985BC => Some("Sexy::SylvesterFish"),
            0x0059872C => Some("Sexy::Ultra"),
            0x005972C4 => Some("Sexy::Warp"),
            0x005A6E34 => Some("Sexy::MenuButtonWidget"),
            _ => None,
        }
    }

    fn get_fields_from_vtable(vtable_address: usize) -> BTreeMap<&'static str, (FieldType, usize)> {
        match vtable_address {
            0x00597D54 => get_fish_fields(),
            0x00596D74 => get_other_type_pet_fields(),
            0x00597EC4 => get_fish_type_pet_fields(),
            0x0059740C => get_alien_fields(),
            _ => get_shared_fields(),
        }
    }

    pub fn serialize_all(&self) -> BTreeMap<String, Vec<FlatMap>> {
        let mut grouped = BTreeMap::<String, Vec<FlatMap>>::new();

        for entity in &self.entities {
            let serialized = entity.clone().serialize();
            let type_name = entity
                .name
                .split("::")
                .last()
                .unwrap_or("Unknown")
                .to_string();
            grouped.entry(type_name).or_default().push(serialized);
        }

        grouped
    }
}

/// Represents a fixed-size array of entities (used for specific cases like MenuButtonWidget).
pub struct EntityArray<const N: usize> {
    pub entities: [Option<Entity>; N],
}

impl<const N: usize> EntityArray<N> {
    pub unsafe fn new(pointer_chain: &[usize]) -> Result<Self, String> {
        unsafe {
            let base_ptr = resolve_pointer_chain(pointer_chain)
                .ok_or("Failed to resolve pointer chain")?
                as *const *const u8;

            if base_ptr.is_null() || (*base_ptr).is_null() {
                return Err("Null base pointer".to_string());
            }

            let vtable_address = **(base_ptr as *const *const *const u8) as usize;
            let name = EntityList::get_classname_from_vtable(vtable_address)
                .ok_or("Unknown vtable address")?;
            let fields = EntityList::get_fields_from_vtable(vtable_address);

            let entities: [Option<Entity>; N] = core::array::from_fn(|i| {
                let address = *(base_ptr.add(i));
                if address.is_null() {
                    None
                } else {
                    Some(Entity::new(address, name, fields.clone()))
                }
            });

            Ok(Self { entities })
        }
    }

    pub fn draw_debug_gui_all(&self) -> Result<(), String> {
        for entity in self.entities.iter().filter(|e| e.is_some()).flatten() {
            entity.draw_debug_gui()?;
        }
        Ok(())
    }

    pub fn serialize_all(&self) -> FlatMap {
        self.entities
            .iter()
            .flat_map(|e| {
                let e_clone = e.clone().unwrap().serialize();
                e_clone
            })
            .collect()
    }
}

#[derive(Clone)]
pub enum FieldType {
    F32,
    F64,
    U32,
    I32,
    U8,
    Ptr,
    PetType,
}

pub enum FieldValue {
    F32(f32),
    U32(u32),
    F64(f64),
    I32(i32),
    U8(u8),
    Ptr(*const u8),
    PetType(u8),
}

impl fmt::Debug for FieldValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::F32(value) => write!(f, "{:.2}", value),
            Self::F64(value) => write!(f, "{:.2}", value),
            Self::U32(value) => write!(f, "{}", value),
            Self::I32(value) => write!(f, "{}", value),
            Self::U8(value) => write!(f, "{}", value),
            Self::Ptr(value) => write!(f, "0x{:X}", *value as usize),
            Self::PetType(value) => write!(f, "{}", get_pet_type_from_id(*value)),
        }
    }
}

impl FieldValue {
    pub fn get_f64(&self) -> f64 {
        match self {
            FieldValue::U8(value) => *value as f64,
            FieldValue::I32(value) => *value as f64,
            FieldValue::F32(value) => *value as f64,
            FieldValue::U32(value) => *value as f64,
            FieldValue::F64(value) => *value,
            FieldValue::PetType(value) => *value as f64,
            FieldValue::Ptr(value) => unsafe { *(*value as *const f64) },
        }
    }

    pub fn get_f32(&self) -> f32 {
        match self {
            FieldValue::F32(value) => *value,
            _ => panic!("Expected f32"),
        }
    }

    pub fn get_u32(&self) -> u32 {
        match self {
            FieldValue::U32(value) => *value,
            _ => panic!("Expected u32"),
        }
    }

    pub fn get_i32(&self) -> i32 {
        match self {
            FieldValue::I32(value) => *value,
            _ => panic!("Expected i32"),
        }
    }

    pub fn get_u8(&self) -> u8 {
        match self {
            FieldValue::U8(value) => *value,
            _ => panic!("Expected u8"),
        }
    }

    pub fn get_ptr(&self) -> *const u8 {
        match self {
            FieldValue::Ptr(value) => *value,
            _ => panic!("Expected *const u8"),
        }
    }
}
