/// One stretch of a console's memory, in the layout of libretro's `retro_memory_descriptor`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Descriptor {
    pub flags: u64,
    pub ptr: *mut std::ffi::c_void,
    pub offset: usize,
    pub start: usize,
    pub select: usize,
    pub disconnect: usize,
    pub len: usize,
    pub addrspace: *const std::ffi::c_char,
}

/// A block of the core's own memory.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    pub ptr: *mut u8,
    pub len: usize,
}

impl Region {
    pub const NONE: Region = Region {
        ptr: std::ptr::null_mut(),
        len: 0,
    };
}

/// Where a running core keeps the console's memory: the map it describes, if it does, and the
/// save, clock, system and video memory it names, in libretro's order. The pointers are good for as long as
/// the core has its game loaded.
#[derive(Debug, Clone, PartialEq)]
pub struct CoreMemory {
    pub map: Vec<Descriptor>,
    pub regions: [Region; 4],
}

impl Default for CoreMemory {
    fn default() -> Self {
        CoreMemory {
            map: Vec::new(),
            regions: [Region::NONE; 4],
        }
    }
}

// Only addresses. Reading through them is what `Client::map` asks its caller to take care of.
unsafe impl Send for Descriptor {}
unsafe impl Send for Region {}
