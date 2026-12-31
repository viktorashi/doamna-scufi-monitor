use esp_bootloader_esp_idf::{
    ota::OtaImageState,
    ota_updater::OtaUpdater,
    partitions::{AppPartitionSubType, Error, PARTITION_TABLE_MAX_LEN},
};
use esp_hal::{Blocking, flash::Flash};

/// A freshly installed image that has not been confirmed yet.
pub fn in_probation(flash: &mut Flash<'_, Blocking>) -> bool {
    let mut buffer = [0; PARTITION_TABLE_MAX_LEN];
    OtaUpdater::new(flash, &mut buffer)
        .and_then(|mut ota| ota.current_ota_state())
        .is_ok_and(|stare| stare == OtaImageState::PendingVerify)
}

/// Back to the image in the other slot, which already proved itself. The
/// bootloader refuses it if it is not a whole image.
pub fn revino(flash: &mut Flash<'_, Blocking>) -> Result<(), Error> {
    let mut buffer = [0; PARTITION_TABLE_MAX_LEN];
    let mut ota = OtaUpdater::new(flash, &mut buffer)?;
    ota.activate_next_partition()?;
    ota.set_current_ota_state(OtaImageState::Valid)
}

/// Keeps the running image. An unconfirmed update is rolled back by the
/// bootloader on the next reset. `true` the first time a new image gets here.
pub fn confirma_firmware(flash: &mut Flash<'_, Blocking>) -> bool {
    confirma(flash).unwrap_or_else(|err| {
        log::error!("Nu pot confirma firmware-ul: {err:?}");
        false
    })
}

fn confirma(flash: &mut Flash<'_, Blocking>) -> Result<bool, Error> {
    let mut buffer = [0; PARTITION_TABLE_MAX_LEN];
    let mut ota = OtaUpdater::new(flash, &mut buffer)?;

    // Only this state: after a rollback the newest entry is the rejected image.
    let nou = ota.current_ota_state()? == OtaImageState::PendingVerify;
    if nou {
        ota.set_current_ota_state(OtaImageState::Valid)?;
        log::info!("Firmware nou confirmat");
    }
    Ok(nou)
}

/// Index of the slot an update goes to, never the running one.
pub fn slot_liber(flash: &mut Flash<'_, Blocking>) -> Result<usize, Error> {
    let mut buffer = [0; PARTITION_TABLE_MAX_LEN];
    let mut ota = OtaUpdater::new(flash, &mut buffer)?;
    let (_, slot) = ota.next_partition()?;
    Ok(usize::from(slot != AppPartitionSubType::Ota0))
}

/// Boot the freshly written slot next, on probation.
pub fn activeaza(flash: &mut Flash<'_, Blocking>) -> Result<(), Error> {
    let mut buffer = [0; PARTITION_TABLE_MAX_LEN];
    let mut ota = OtaUpdater::new(flash, &mut buffer)?;
    ota.activate_next_partition()?;
    ota.set_current_ota_state(OtaImageState::New)
}
