//! Deep Vein Logistics — ядро симуляции.
//! `sim` — вся игровая логика (карта, тьма, ЛЭП на petgraph, свободные конвейеры, производство, ИИ).
//! `json` — снимок состояния и команды. `wasm` — C-ABI для браузерной сборки.
pub mod defs;
pub mod json;
pub mod map;
pub mod sim;

use sim::Sim;
use std::cell::RefCell;

thread_local! { static SIM: RefCell<Option<Box<Sim>>> = const { RefCell::new(None) }; }

fn with<R>(f: impl FnOnce(&mut Sim) -> R) -> Option<R> { SIM.with(|s| s.borrow_mut().as_mut().map(|b| f(b.as_mut()))) }
fn put(sim: &mut Sim, txt: String) -> *const u8 {
    sim.out = txt.into_bytes();
    sim.out.push(0);
    sim.out.as_ptr()
}

#[no_mangle] pub extern "C" fn dvl_new(seed: u32, diff: u32) { SIM.with(|s| *s.borrow_mut() = Some(Box::new(Sim::new(seed, diff as u8)))); }
#[no_mangle] pub extern "C" fn dvl_tick(n: u32) { with(|s| { for _ in 0..n { s.tick(); } }); }
#[no_mangle] pub extern "C" fn dvl_cmd(ptr: *const u8, len: u32) -> *const u8 {
    with(|s| {
        let bytes = unsafe { std::slice::from_raw_parts(ptr, len as usize) };
        let v: serde_json::Value = serde_json::from_slice(bytes).unwrap_or(serde_json::Value::Null);
        let r = s.command(&v);
        put(s, serde_json::to_string(&r).unwrap_or_default())
    }).unwrap_or(std::ptr::null())
}
#[no_mangle] pub extern "C" fn dvl_snap() -> *const u8 {
    with(|s| { let v = s.snapshot(); put(s, serde_json::to_string(&v).unwrap_or_default()) }).unwrap_or(std::ptr::null())
}
#[no_mangle] pub extern "C" fn dvl_defs() -> *const u8 {
    with(|s| { let v = s.defs_json(); put(s, serde_json::to_string(&v).unwrap_or_default()) }).unwrap_or(std::ptr::null())
}
/// w*h*5 байт: порода, руда, разведано, свет (0..255), видно сейчас.
#[no_mangle] pub extern "C" fn dvl_bytes() -> *const u8 {
    with(|s| {
        s.bin.clear();
        s.bin.extend_from_slice(&s.map.rock);
        s.bin.extend_from_slice(&s.map.ore);
        s.bin.extend_from_slice(&s.map.explored);
        s.bin.extend(s.map.light.iter().map(|l| (l.clamp(0.0, 1.0) * 255.0) as u8));
        s.bin.extend_from_slice(&s.map.seen);
        s.bin.as_ptr()
    }).unwrap_or(std::ptr::null())
}
#[no_mangle] pub extern "C" fn dvl_alloc(n: u32) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n as usize);
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}
