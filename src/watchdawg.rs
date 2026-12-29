//! Three layers, each catching what the previous one cannot:
//!
//! - task (TIMG0): the executor stopped running futures, so something blocks or
//!   spins;
//! - interrupt (TIMG1): the timer interrupt stopped being served, so interrupts
//!   are masked or an interrupt handler is stuck;
//! - RTC: everything else, including a hang during startup. It has its own clock.
//!
//! The first two panic from a higher priority interrupt, which leaves a crash
//! report with a backtrace. If even that cannot run, their next stage resets.

use core::cell::RefCell;

use critical_section::Mutex;
use embassy_time::{Duration, Timer};
use esp_hal::{
    handler,
    interrupt::Priority,
    peripherals::{RTC_TIMER, TIMG0, TIMG1},
    rtc_cntl::{Rtc, Rwdt, RwdtStage},
    time::Duration as HalDuration,
    timer::{
        PeriodicTimer,
        timg::{MwdtStage, MwdtStageAction, TimerGroup, Wdt},
    },
};

macro_rules! activeaza_intreruperea {
    ($timg:ident) => {{
        let regs = $timg::regs();
        regs.wdtwprotect()
            .write(|w| unsafe { w.wdt_wkey().bits(0x50D8_3AA1) });
        regs.wdtconfig0()
            .modify(|_, w| w.wdt_level_int_en().set_bit());
        regs.wdtwprotect()
            .write(|w| unsafe { w.wdt_wkey().bits(0) });
        regs.int_ena().modify(|_, w| w.wdt().set_bit());
    }};
}

// Generous: the slowest legitimate blocking work (flash erases, the TLS key
// exchange) is well under a second.
const TASK: HalDuration = HalDuration::from_secs(10);
const INTRERUPERI: HalDuration = HalDuration::from_secs(2);
const RESETARE: HalDuration = HalDuration::from_secs(2);
const RTC: HalDuration = HalDuration::from_secs(30);

type Ceas = PeriodicTimer<'static, esp_hal::Blocking>;

static CEAS: Mutex<RefCell<Option<Ceas>>> = Mutex::new(RefCell::new(None));

pub struct Caini {
    rtc: Rwdt,
}

/// Call right after `esp_hal::init`, which turns off the bootloader's watchdawg.
pub fn da_drumu_la_caini(rtc: RTC_TIMER<'static>, timg1: TIMG1<'static>) -> Caini {
    let mut rtc = Rtc::new(rtc).rwdt;
    rtc.set_timeout(RwdtStage::Stage0, RTC);
    rtc.enable();

    let grup = TimerGroup::new(timg1);
    let mut ceas = PeriodicTimer::new(grup.timer0);
    ceas.set_interrupt_handler(hraneste_intreruperi);
    ceas.start(HalDuration::from_millis(500))
        .expect("watchdawg feeding period");
    ceas.listen();
    critical_section::with(|cs| CEAS.borrow_ref_mut(cs).replace(ceas));
    arma(grup.wdt, INTRERUPERI, intreruperi_blocate);
    // `esp-hal` leaves this ESP32 interrupt enable bit alone.
    activeaza_intreruperea!(TIMG1);

    Caini { rtc }
}

impl Caini {
    /// Run next to the application's futures: it only gets to feed while the
    /// executor does its job. Startup is covered by the RTC watchdawg alone.
    pub async fn hraneste(mut self) -> ! {
        let mut task = Wdt::<TIMG0<'static>>::new();
        arma(Wdt::<TIMG0<'static>>::new(), TASK, task_blocat);
        activeaza_intreruperea!(TIMG0);
        loop {
            task.feed();
            self.rtc.feed();
            Timer::after(Duration::from_secs(1)).await;
        }
    }
}

fn arma<TG>(mut wdt: Wdt<TG>, timp: HalDuration, handler: esp_hal::interrupt::InterruptHandler)
where
    TG: esp_hal::timer::timg::TimerGroupInstance,
{
    use esp_hal::interrupt::InterruptConfigurable;

    wdt.set_interrupt_handler(handler);
    // Enabling resets the stage actions, so it goes first.
    wdt.enable();
    wdt.set_timeout(MwdtStage::Stage0, timp);
    wdt.set_timeout(MwdtStage::Stage1, RESETARE);
    wdt.set_stage_action(MwdtStage::Stage0, MwdtStageAction::Interrupt);
    wdt.set_stage_action(MwdtStage::Stage1, MwdtStageAction::ResetSystem);
    wdt.feed();
}

#[handler(priority = Priority::Priority1)]
fn hraneste_intreruperi() {
    critical_section::with(|cs| {
        if let Some(ceas) = CEAS.borrow_ref_mut(cs).as_mut() {
            ceas.clear_interrupt();
        }
    });
    Wdt::<TIMG1<'static>>::new().feed();
}

#[handler(priority = Priority::Priority3)]
fn task_blocat() {
    panic!("watchdawg de task: executorul e blocat");
}

#[handler(priority = Priority::Priority3)]
fn intreruperi_blocate() {
    panic!("watchdawg de intreruperi: o intrerupere e blocata");
}
