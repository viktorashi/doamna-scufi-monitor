//! Wi-Fi association, reconnects, and the Embassy IP stack.

use embassy_executor::Spawner;
use embassy_net::{Config as NetConfig, Runner, Stack, StackResources};
use embassy_time::{Duration, with_timeout};
use esp_hal::{peripherals::WIFI, rng::Rng};
use esp_radio::wifi::{
    AuthenticationMethodConfig, Config as WifiConfig, Interface, WifiController, sta::StationConfig,
};
use static_cell::StaticCell;

static RESOURCES: StaticCell<StackResources<3>> = StaticCell::new();

/// Start after the allocator and scheduler, and fail if Wi-Fi/DHCP cannot start.
pub async fn start(
    wifi: WIFI<'static>,
    spawner: Spawner,
    ssid: &str,
    password: &str,
) -> Stack<'static> {
    let mut controller = match WifiController::new(wifi, Default::default()) {
        Ok(controller) => controller,
        Err(error) => {
            panic!("Wi-Fi initialization failed: {:?}", error);
        }
    };
    let ssid = match ssid.try_into() {
        Ok(ssid) => ssid,
        Err(_) => {
            panic!("invalid Wi-Fi SSID; notifications unavailable");
        }
    };
    let password = match password.try_into() {
        Ok(password) => password,
        Err(_) => {
            panic!("invalid Wi-Fi password; notifications unavailable");
        }
    };
    let config = WifiConfig::Station(
        StationConfig::default()
            .with_ssid(ssid)
            .with_authentication(AuthenticationMethodConfig::Wpa2Personal(password)),
    );
    if let Err(error) = controller.set_config(&config) {
        panic!("Wi-Fi configuration failed: {:?}", error);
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
    with_timeout(Duration::from_secs(45), stack.wait_config_up())
        .await
        .expect("Wi-Fi/DHCP did not obtain an IP address within 45 seconds");
    spawner.spawn(watch_config(stack).expect("network watchdog already running"));
    stack
}

#[embassy_executor::task]
async fn run_stack(mut runner: Runner<'static, Interface>) -> ! {
    runner.run().await
}

#[embassy_executor::task]
async fn maintain_wifi(mut controller: WifiController<'static>) -> ! {
    with_timeout(Duration::from_secs(30), controller.connect_async())
        .await
        .expect("Wi-Fi connection timed out")
        .expect("Wi-Fi connection failed");
    log::info!("Wi-Fi connected");
    let result = controller.wait_for_disconnect_async().await;
    panic!(
        "Wi-Fi disconnected or connection monitor failed: {:?}",
        result
    );
}

#[embassy_executor::task]
async fn watch_config(stack: Stack<'static>) -> ! {
    stack.wait_config_down().await;
    panic!("Wi-Fi lost its IP configuration");
}
