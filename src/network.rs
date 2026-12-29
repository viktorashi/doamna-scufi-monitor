use embassy_executor::Spawner;
use embassy_net::{Config as NetConfig, Runner, Stack, StackResources};
use embassy_time::{Duration, Timer};
use esp_hal::{peripherals::WIFI, rng::Rng};
use esp_radio::wifi::{
    AuthenticationMethodConfig, Config as WifiConfig, Interface, WifiController, sta::StationConfig,
};
use static_cell::StaticCell;

// DHCP, DNS, the sender's TCP socket and the topic probe's.
static RESOURCES: StaticCell<StackResources<4>> = StaticCell::new();

/// Returns without waiting for a connection, so nothing else depends on Wi-Fi.
pub fn start(wifi: WIFI<'static>, spawner: Spawner, ssid: &str, password: &str) -> Stack<'static> {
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
    stack
}

#[embassy_executor::task]
async fn run_stack(mut runner: Runner<'static, Interface>) -> ! {
    runner.run().await
}

#[embassy_executor::task]
async fn maintain_wifi(mut controller: WifiController<'static>) -> ! {
    loop {
        if let Err(error) = controller.connect_async().await {
            log::error!("Wi-Fi connection failed: {:?}; retrying", error);
            Timer::after(Duration::from_secs(5)).await;
            continue;
        }
        log::info!("Wi-Fi connected");
        let result = controller.wait_for_disconnect_async().await;
        log::error!(
            "Wi-Fi disconnected or monitor failed: {:?}; reconnecting",
            result
        );
    }
}
