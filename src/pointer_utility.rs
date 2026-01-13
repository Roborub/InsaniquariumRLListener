use crate::BASE_OFFSET;

#[repr(C)]
pub struct CppVector {
    pub first: *const u8,
    pub last: *const u8,
    pub end: *const u8,
}

pub unsafe fn resolve_pointer_chain(offsets: &[usize]) -> Option<usize> {
    let mut address = BASE_OFFSET;

    for &offset in offsets.iter() {
        address = unsafe { *(address as *const usize) };
        if address == 0 {
            return None;
        }
        address += offset;
    }

    Some(address)
}
