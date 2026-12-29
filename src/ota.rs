use esp_bootloader_esp_idf::{
    ota::OtaImageState,
    ota_updater::OtaUpdater,
    partitions::{Error, PARTITION_TABLE_MAX_LEN},
};
use esp_hal::{
    flash::{Config as FlashConfig, Flash},
    peripherals::FLASH,
};

/// Keeps the running image. An unconfirmed update is rolled back by the
/// bootloader on the next reset.
pub fn confirma_firmware(peripheral: FLASH<'_>) {
    if let Err(err) = confirma(peripheral) {
        log::error!("Nu pot confirma firmware-ul: {err:?}");
    }
}

fn confirma(peripheral: FLASH<'_>) -> Result<(), Error> {
    let mut flash =
        Flash::new(peripheral, FlashConfig::default()).expect("flash initialization failed");
    let mut buffer = [0; PARTITION_TABLE_MAX_LEN];
    let mut ota = OtaUpdater::new(&mut flash, &mut buffer)?;

    // Only this state: after a rollback the newest entry is the rejected image.
    if ota.current_ota_state()? == OtaImageState::PendingVerify {
        ota.set_current_ota_state(OtaImageState::Valid)?;
        log::info!("Firmware nou confirmat");
    }
    Ok(())
}
