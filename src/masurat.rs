//! Cheap one-shot memory profile: paint the unused main stack at boot, then see
//! how far down it was ever written.

const MODEL: u32 = 0xa5a5_a5a5;
// Above the stack guard word that esp-hal watches.
const GARDA: usize = 256;

unsafe extern "C" {
    static _stack_end_cpu0: u32;
    static _stack_start_cpu0: u32;
}

fn margini() -> (usize, usize) {
    // Linker symbols: only their addresses are used.
    (
        &raw const _stack_end_cpu0 as usize + GARDA,
        &raw const _stack_start_cpu0 as usize,
    )
}

/// Call first thing in `main`, while the stack is still shallow.
pub fn vopseste_stiva() {
    let (jos, _) = margini();
    let marker = 0u32;
    let mut adresa = jos;
    while adresa < core::hint::black_box(&raw const marker) as usize - 512 {
        // SAFETY: below the current frame, inside the stack region.
        unsafe { (adresa as *mut u32).write_volatile(MODEL) };
        adresa += 4;
    }
}

pub fn raporteaza_memoria() {
    let (jos, sus) = margini();
    let mut adresa = jos;
    // SAFETY: reads inside the stack region.
    while adresa < sus && unsafe { (adresa as *const u32).read_volatile() } == MODEL {
        adresa += 4;
    }
    log::info!(
        "Masurat: stiva neatinsa {} din {} B, heap liber {} B",
        adresa - jos,
        sus - jos,
        esp_alloc::HEAP.free()
    );
}
