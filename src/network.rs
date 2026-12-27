//! Wi-Fi association, reconnects, and the Embassy IP stack.

use embassy_executor::Spawner;
use embassy_net::{Config as NetConfig, Runner, Stack, StackResources};
use embassy_time::{Duration, Timer};
use esp_hal::{peripherals::WIFI, rng::Rng};
use esp_radio::wifi::{
    AuthenticationMethodConfig, Config as WifiConfig, Interface, WifiController, sta::StationConfig,
};
use static_cell::StaticCell;

static RESOURCES: StaticCell<StackResources<3>> = StaticCell::new();

/// Start after the allocator and `esp_rtos::start`; never waits for Wi-Fi.
pub fn start(wifi: WIFI<'static>, spawner: Spawner) -> Option<Stack<'static>> {
    let mut controller = match WifiController::new(wifi, Default::default()) {
        Ok(controller) => controller,
        Err(error) => {
            log::error!(
                "Wi-Fi initialization failed; notifications unavailable: {:?}",
                error
            );
            return None;
        }
    };
    let ssid = match env!("SSID").try_into() {
        Ok(ssid) => ssid,
        Err(_) => {
            log::error!("invalid Wi-Fi SSID; notifications unavailable");
            return None;
        }
    };
    let password = match env!("PASSWORD").try_into() {
        Ok(password) => password,
        Err(_) => {
            log::error!("invalid Wi-Fi password; notifications unavailable");
            return None;
        }
    };
    let config = WifiConfig::Station(
        StationConfig::default()
            .with_ssid(ssid)
            .with_authentication(AuthenticationMethodConfig::Wpa2Personal(password)),
    );
    if let Err(error) = controller.set_config(&config) {
        log::error!(
            "Wi-Fi configuration failed; notifications unavailable: {:?}",
            error
        );
        return None;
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
    spawner.spawn(maintain_wifi(controller).expect("Wi-Fi task already running"));
    Some(stack)
}

#[embassy_executor::task]
async fn run_stack(mut runner: Runner<'static, Interface>) -> ! {
    runner.run().await
}

#[embassy_executor::task]
async fn maintain_wifi(mut controller: WifiController<'static>) -> ! {
    loop {
        match controller.connect_async().await {
            Ok(_) => {
                log::info!("Wi-Fi connected");
                if let Err(error) = controller.wait_for_disconnect_async().await {
                    log::error!("Wi-Fi disconnect wait failed: {:?}", error);
                }
                log::error!("Wi-Fi disconnected");
            }
            Err(error) => log::error!("Wi-Fi connection failed: {:?}", error),
        }
        Timer::after(Duration::from_secs(5)).await;
    }
}
