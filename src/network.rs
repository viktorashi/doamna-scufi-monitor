use embassy_executor::Spawner;
use embassy_net::{Config as NetConfig, Runner, Stack, StackResources};
use embassy_time::{Duration, Timer};
use esp_hal::{peripherals::WIFI, rng::Rng};
use esp_radio::wifi::{
    AuthenticationMethodConfig, Config as WifiConfig, ConnectionError, Interface, PowerSaveMode,
    WifiController, sta::StationConfig,
};
use static_cell::StaticCell;

use crate::{pachet::Config, setari::Retele};

// DHCP, DNS, the sender's TCP socket and the updater's.
const WIFI_HEAP_SIZE: usize = 36 * 1024;
const ESECURI_PANA_LA_SCHIMB: u8 = 3;

static RESOURCES: StaticCell<StackResources<4>> = StaticCell::new();

fn statie(retea: &Config) -> WifiConfig {
    // `Config::noua` already bounds both lengths.
    WifiConfig::Station(
        StationConfig::default()
            .with_ssid(retea.ssid.as_str().try_into().expect("SSID length"))
            .with_authentication(AuthenticationMethodConfig::Wpa2Personal(
                retea.parola.as_str().try_into().expect("password length"),
            )),
    )
}

/// Returns without waiting for a connection, so nothing else depends on Wi-Fi.
/// `None` if there is no network to connect to.
pub fn start(
    wifi: WIFI<'static>,
    spawner: Spawner,
    retele: &'static Retele,
) -> Option<Stack<'static>> {
    let prima = retele.first()?;
    // The radio needs additional heap. `WIFI` is consumed, so this runs once.
    esp_alloc::heap_allocator!(size: WIFI_HEAP_SIZE);
    let mut controller = match WifiController::new(wifi, Default::default()) {
        Ok(controller) => controller,
        Err(error) => {
            panic!("Wi-Fi initialization failed: {:?}", error);
        }
    };
    if let Err(error) = controller.set_config(&statie(prima)) {
        panic!("Wi-Fi configuration failed: {:?}", error);
    }

    // Off by default, which keeps the receiver on and the chip warm.
    if let Err(error) = controller.set_power_saving(PowerSaveMode::Minimum) {
        log::error!("Wi-Fi power saving failed: {:?}", error);
    }

    let rng = Rng::new();
    let seed = (u64::from(rng.random()) << 32) | u64::from(rng.random());
    let (stack, runner) = embassy_net::new(
        Interface::station(),
        NetConfig::dhcpv4(Default::default()),
        RESOURCES.init(StackResources::new()),
        seed,
    );
    spawner.spawn(run_stack(runner).expect("network task already running"));
    spawner.spawn(maintain_wifi(controller, retele).expect("Wi-Fi task already running"));
    Some(stack)
}

#[embassy_executor::task]
async fn run_stack(mut runner: Runner<'static, Interface>) -> ! {
    runner.run().await
}

#[embassy_executor::task]
async fn maintain_wifi(mut controller: WifiController<'static>, retele: &'static Retele) -> ! {
    let (mut curenta, mut esecuri) = (0, 0);
    loop {
        if let Err(error) = controller.connect_async().await {
            // Only the reason: the full error names the network and its address,
            // and errors leave the device.
            match error {
                ConnectionError::Failed(info) => {
                    log::error!("Wi-Fi connection failed: {:?}; retrying", info.reason);
                }
                other => log::error!("Wi-Fi connection failed: {other:?}; retrying"),
            }
            esecuri += 1;
            // Alternate with the previous network in case the password has not
            // been changed yet.
            if esecuri == ESECURI_PANA_LA_SCHIMB && retele.len() > 1 {
                esecuri = 0;
                curenta = (curenta + 1) % retele.len();
                if let Err(error) = controller.set_config(&statie(&retele[curenta])) {
                    log::error!("Wi-Fi configuration failed: {:?}", error);
                }
            }
            Timer::after(Duration::from_secs(5)).await;
            continue;
        }
        esecuri = 0;
        log::info!("Wi-Fi connected");
        let result = controller.wait_for_disconnect_async().await;
        log::error!(
            "Wi-Fi disconnected: {:?}; reconnecting",
            result.map(|info| info.reason)
        );
    }
}
